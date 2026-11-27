//! munsif.im HTTP server: Axum router, auth middleware, CSRF origin check,
//! page guards, uploads, CSV export, migrations and demo seed.

pub mod seed;
pub mod xlsx;

use app::ssr::auth::{self, AuthCtx, SESSION_COOKIE};
use app::ssr::svc::tasks::{allowed_extension, FileMeta, MAX_UPLOAD_MB};
use app::ssr::{cookie_from_headers, svc, AppError, AppState};
use app::{shell, App};
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use leptos::prelude::*;
use leptos_axum::{generate_route_list, LeptosRoutes};
use sqlx::PgPool;
use std::path::PathBuf;
use tower_http::services::ServeDir;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// Leptos options from env (cargo-leptos sets the same variables).
pub fn leptos_options() -> LeptosOptions {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    let addr = env("LEPTOS_SITE_ADDR", &env("SITE_ADDR", "127.0.0.1:3200"));
    LeptosOptions::builder()
        .output_name(env("LEPTOS_OUTPUT_NAME", "munsifim"))
        .site_root(env("LEPTOS_SITE_ROOT", "target/site"))
        .site_pkg_dir(env("LEPTOS_SITE_PKG_DIR", "pkg"))
        .site_addr(addr.parse::<std::net::SocketAddr>().expect("SITE_ADDR"))
        .build()
}

/// Run pending migrations; if any are pending and `PRE_MIGRATE_CMD` is set,
/// run it first (e.g. a pg_dump into DATA_DIR/backups) and abort on failure.
pub async fn migrate(pool: &PgPool) -> anyhow_like::Result<()> {
    let applied: Vec<(i64,)> = sqlx::query_as("select version from _sqlx_migrations where success")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let pending: Vec<i64> = MIGRATOR
        .iter()
        .map(|m| m.version)
        .filter(|v| !applied.iter().any(|a| a.0 == *v))
        .collect();
    if !pending.is_empty() && !applied.is_empty() {
        match std::env::var("PRE_MIGRATE_CMD") {
            Ok(cmd) if !cmd.trim().is_empty() => {
                tracing::info!("pre-migration hook: {} pending, running PRE_MIGRATE_CMD", pending.len());
                let st = tokio::process::Command::new("sh").arg("-c").arg(&cmd).status().await?;
                if !st.success() {
                    return Err(anyhow_like::msg("PRE_MIGRATE_CMD failed, migrations not applied"));
                }
            }
            _ => tracing::warn!(
                "pre-migration hook: {} pending migration(s) and no PRE_MIGRATE_CMD set (placeholder for a pg_dump backup)",
                pending.len()
            ),
        }
    }
    MIGRATOR.run(pool).await?;
    Ok(())
}

/// Tiny error helper so the binary does not need anyhow.
pub mod anyhow_like {
    pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
    pub fn msg(s: &str) -> Box<dyn std::error::Error + Send + Sync> {
        s.to_string().into()
    }
}

pub fn build_app(state: AppState) -> Router {
    let routes = generate_route_list(App);
    let ctx_state = state.clone();
    let style_dir = std::env::var("STYLE_DIR").unwrap_or_else(|_| "style".into());
    Router::new()
        .route("/logout", post(logout))
        .route("/export/ranking.csv", get(export_csv))
        .route("/export/ranking.xlsx", get(export_ranking_xlsx))
        .route("/export/tasks.csv", get(export_tasks_csv))
        .route("/export/tasks.xlsx", get(export_tasks_xlsx))
        .route(
            "/upload/task/{id}",
            post(upload).layer(DefaultBodyLimit::max(
                (MAX_UPLOAD_MB as usize + 1) * 1024 * 1024,
            )),
        )
        .route("/files/{id}", get(download))
        .route("/healthz", get(health))
        .route("/join", get(join_redirect))
        .nest_service("/style", ServeDir::new(style_dir))
        .leptos_routes_with_context(
            &state,
            routes,
            move || provide_context(ctx_state.clone()),
            {
                let o = state.leptos_options.clone();
                move || shell(o.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler::<AppState, _>(shell))
        .layer(middleware::from_fn(page_guard))
        .layer(middleware::from_fn_with_state(state.clone(), auth_mw))
        .layer(middleware::from_fn(csrf_mw))
        .layer(middleware::from_fn(headers_mw))
        .with_state(state)
}

async fn auth_mw(State(st): State<AppState>, mut req: Request, next: Next) -> Response {
    if let Some(tok) = cookie_from_headers(req.headers(), SESSION_COOKIE) {
        match auth::resolve(&st.pool, &tok).await {
            Ok(Some(ctx)) => {
                req.extensions_mut().insert(ctx);
            }
            Ok(None) => {}
            Err(e) => tracing::warn!("session resolve failed: {e:?}"),
        }
    }
    next.run(req).await
}

/// Reject cross-site state-changing requests (Origin/Referer must match Host).
async fn csrf_mw(req: Request, next: Next) -> Response {
    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        let host = req
            .headers()
            .get(header::HOST)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("");
        let src = req
            .headers()
            .get(header::ORIGIN)
            .or_else(|| req.headers().get(header::REFERER))
            .and_then(|h| h.to_str().ok())
            .map(|s| s.to_string());
        if let Some(src) = src {
            let src_host = src
                .split("://")
                .nth(1)
                .unwrap_or("")
                .split('/')
                .next()
                .unwrap_or("");
            if src == "null" || src_host != host {
                return (StatusCode::FORBIDDEN, "cross-site request blocked").into_response();
            }
        }
    }
    next.run(req).await
}

async fn headers_mw(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    let is_html = h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.starts_with("text/html"))
        .unwrap_or(false);
    if is_html {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    res
}

/// Which role a page needs. None = public.
pub fn page_rule(path: &str) -> Option<&'static [&'static str]> {
    const ANY: &[&str] = &["root", "coordinator", "mentor", "participant"];
    const MEMBER: &[&str] = &["coordinator", "mentor", "participant"];
    let seg = |p: &str| path == p || path.starts_with(&format!("{p}/"));
    if seg("/root") {
        Some(&["root"])
    } else if seg("/admin") {
        Some(&["coordinator"])
    } else if seg("/review") {
        Some(&["coordinator", "mentor"])
    } else if seg("/home") || seg("/tasks") || seg("/team") {
        Some(&["participant", "coordinator", "mentor"])
    } else if seg("/map")
        || seg("/modules")
        || seg("/ranking")
        || seg("/teams")
        || seg("/u")
        || seg("/profile")
    {
        Some(MEMBER)
    } else if seg("/settings") || seg("/notifications") || seg("/menu") {
        Some(ANY)
    } else {
        None
    }
}

/// Redirect page requests that need a login or another role.
async fn page_guard(req: Request, next: Next) -> Response {
    if req.method() != Method::GET {
        return next.run(req).await;
    }
    let path = req.uri().path().to_string();
    let ctx = req.extensions().get::<AuthCtx>().cloned();
    if path == "/login" {
        if let Some(c) = &ctx {
            return Redirect::to(auth::home_for_role(&c.role)).into_response();
        }
    }
    if let Some(roles) = page_rule(&path) {
        match &ctx {
            None => return Redirect::to("/login").into_response(),
            Some(c) if !roles.contains(&c.role.as_str()) => {
                return Redirect::to(auth::home_for_role(&c.role)).into_response()
            }
            _ => {}
        }
    }
    next.run(req).await
}

fn err_response(e: AppError) -> Response {
    (e.status(), e.code()).into_response()
}

async fn logout(State(st): State<AppState>, req: Request) -> Response {
    if let Some(tok) = cookie_from_headers(req.headers(), SESSION_COOKIE) {
        let _ = auth::delete_session(&st.pool, &tok).await;
    }
    let mut res = Redirect::to("/login").into_response();
    res.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&auth::clear_session_cookie()).unwrap(),
    );
    res
}

/// Landing invite form: `/join?code=abc 12` -> `/join/ABC12`.
async fn join_redirect(
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let code = svc::account::normalize_code(q.get("code").map(|s| s.as_str()).unwrap_or(""));
    if code.is_empty() {
        Redirect::to("/login").into_response()
    } else {
        Redirect::to(&format!("/join/{code}")).into_response()
    }
}

async fn health(State(st): State<AppState>) -> Response {
    match sqlx::query_as::<_, (i32,)>("select 1")
        .fetch_one(&st.pool)
        .await
    {
        Ok(_) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            r#"{"ok":true}"#,
        )
            .into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, r#"{"ok":false}"#).into_response(),
    }
}

async fn export_csv(State(st): State<AppState>, req: Request) -> Response {
    let Some(ctx) = req.extensions().get::<AuthCtx>().cloned() else {
        return err_response(AppError::Unauthorized);
    };
    match svc::admin::ranking_csv(&st.pool, &ctx).await {
        Ok(csv) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"ranking.csv\"",
                ),
            ],
            format!("\u{feff}{csv}"),
        )
            .into_response(),
        Err(e) => err_response(e),
    }
}

fn file_response(bytes: Vec<u8>, mime: &'static str, name: &str) -> Response {
    let mut res = Response::new(Body::from(bytes));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    res
}

async fn export_tasks_csv(State(st): State<AppState>, req: Request) -> Response {
    let Some(ctx) = req.extensions().get::<AuthCtx>().cloned() else {
        return err_response(AppError::Unauthorized);
    };
    match svc::admin::tasks_csv(&st.pool, &ctx).await {
        Ok(csv) => file_response(
            format!("\u{feff}{csv}").into_bytes(),
            "text/csv; charset=utf-8",
            "task-results.csv",
        ),
        Err(e) => err_response(e),
    }
}

const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

async fn export_ranking_xlsx(State(st): State<AppState>, req: Request) -> Response {
    let Some(ctx) = req.extensions().get::<AuthCtx>().cloned() else {
        return err_response(AppError::Unauthorized);
    };
    if !(ctx.is_coordinator() || ctx.is_mentor()) {
        return err_response(AppError::Forbidden);
    }
    let data = match svc::learn::ranking(&st.pool, &ctx).await {
        Ok(d) => d,
        Err(e) => return err_response(e),
    };
    match xlsx::ranking(&data, &ctx.lang, &ctx.program_name) {
        Ok(bytes) => file_response(bytes, XLSX_MIME, "ranking.xlsx"),
        Err(e) => err_response(AppError::Internal(e)),
    }
}

async fn export_tasks_xlsx(State(st): State<AppState>, req: Request) -> Response {
    let Some(ctx) = req.extensions().get::<AuthCtx>().cloned() else {
        return err_response(AppError::Unauthorized);
    };
    let rows = match svc::admin::task_results(&st.pool, &ctx).await {
        Ok(r) => r,
        Err(e) => return err_response(e),
    };
    match xlsx::tasks(&rows, &ctx.lang) {
        Ok(bytes) => file_response(bytes, XLSX_MIME, "task-results.xlsx"),
        Err(e) => err_response(AppError::Internal(e)),
    }
}

async fn upload(State(st): State<AppState>, Path(task_id): Path<i64>, req: Request) -> Response {
    let Some(ctx) = req.extensions().get::<AuthCtx>().cloned() else {
        return Redirect::to("/login").into_response();
    };
    let back = |key: Option<&str>| {
        let url = match key {
            Some(k) => format!("/tasks/{task_id}?upload_error={k}"),
            None => format!("/tasks/{task_id}"),
        };
        Redirect::to(&url).into_response()
    };
    // permission check before reading the body
    if let Err(e) = svc::tasks::prepare_submission(&st.pool, &ctx, task_id).await {
        return back(Some(e.code()));
    }
    let mut mp = match Multipart::from_request(req, &()).await {
        Ok(m) => m,
        Err(_) => return back(Some("err.file_required")),
    };
    while let Ok(Some(field)) = mp.next_field().await {
        if field.name() != Some("file") {
            continue;
        }
        let name = field.file_name().unwrap_or("file").to_string();
        let Some(ext) = allowed_extension(&name) else {
            return back(Some("err.file_type"));
        };
        let mime = field
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(_) => return back(Some("err.file_size")),
        };
        if bytes.is_empty() {
            return back(Some("err.file_required"));
        }
        if bytes.len() as u64 > MAX_UPLOAD_MB * 1024 * 1024 {
            return back(Some("err.file_size"));
        }
        let rel = format!(
            "uploads/{}/{}.{ext}",
            ctx.org_id.unwrap_or(0),
            uuid::Uuid::new_v4()
        );
        let full: PathBuf = st.data_dir.join(&rel);
        if let Some(dir) = full.parent() {
            if tokio::fs::create_dir_all(dir).await.is_err() {
                return back(Some("err.internal"));
            }
        }
        if tokio::fs::write(&full, &bytes).await.is_err() {
            return back(Some("err.internal"));
        }
        let clean_name: String = name
            .chars()
            .filter(|c| !c.is_control() && *c != '/' && *c != '\\' && *c != '"')
            .take(120)
            .collect();
        let meta = FileMeta {
            name: clean_name,
            path: rel,
            size: bytes.len() as i64,
            mime,
        };
        return match svc::tasks::create_submission(&st.pool, &ctx, task_id, None, None, Some(meta))
            .await
        {
            Ok(_) => back(None),
            Err(e) => {
                let _ = tokio::fs::remove_file(&full).await;
                back(Some(e.code()))
            }
        };
    }
    back(Some("err.file_required"))
}

use axum::extract::FromRequest;

async fn download(State(st): State<AppState>, Path(id): Path<i64>, req: Request) -> Response {
    let Some(ctx) = req.extensions().get::<AuthCtx>().cloned() else {
        return err_response(AppError::Unauthorized);
    };
    let (rel, name, _mime) = match svc::tasks::submission_file(&st.pool, &ctx, id).await {
        Ok(v) => v,
        Err(e) => return err_response(e),
    };
    if rel.contains("..") {
        return err_response(AppError::NotFound);
    }
    match tokio::fs::read(st.data_dir.join(&rel)).await {
        Ok(bytes) => {
            let mut res = Response::new(Body::from(bytes));
            let h = res.headers_mut();
            h.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            );
            let disp = format!(
                "attachment; filename=\"{}\"",
                name.replace(|c: char| !c.is_ascii() || c == '"', "_")
            );
            if let Ok(v) = HeaderValue::from_str(&disp) {
                h.insert(header::CONTENT_DISPOSITION, v);
            }
            res
        }
        Err(_) => err_response(AppError::NotFound),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_rules() {
        assert_eq!(page_rule("/"), None);
        assert_eq!(page_rule("/login"), None);
        assert_eq!(page_rule("/join/ABC"), None);
        assert_eq!(page_rule("/root"), Some(&["root"][..]));
        assert_eq!(page_rule("/admin/map"), Some(&["coordinator"][..]));
        assert!(page_rule("/review/3").unwrap().contains(&"mentor"));
        assert!(!page_rule("/review").unwrap().contains(&"participant"));
        assert!(page_rule("/modules/1").unwrap().contains(&"participant"));
        assert_eq!(page_rule("/administrator"), None);
    }
}
