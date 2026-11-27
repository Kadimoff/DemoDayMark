//! F2 DemoDay: the jury stage of a programme (port of the Node app DemoDayMark).
//!
//! Routes live under `/dd/api/*` (JSON) and `/dd/ws` (WebSocket); pages are
//! Leptos routes in the app crate. Coordinators act on their current
//! programme's DemoDay; jurors and teams have their own sessions (cookies
//! `mjj` / `mjt`), bound to one DemoDay of an active programme.

pub mod admin;
pub mod export;
pub mod files;
pub mod hub;
pub mod juror;
pub mod legacy;
pub mod public;
pub mod qr;
pub mod repo;
pub mod team;
pub mod ws;

pub use hub::Hub;

use app::ssr::auth::{token_hash, AuthCtx};
use app::ssr::{cookie_from_headers, AppState};
use axum::extract::{DefaultBodyLimit, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use repo::{now_ms, EventRow};
use serde::Serialize;

pub const JUROR_COOKIE: &str = "mjj";
pub const TEAM_COOKIE: &str = "mjt";
pub const SESSION_MS: i64 = 7 * 24 * 3600 * 1000;

/// JSON error: `{"error": "<i18n key>", "message": "<text>"}` with an HTTP status.
#[derive(Debug)]
pub struct ApiErr(pub StatusCode, pub String, pub String);

impl ApiErr {
    pub fn new(s: StatusCode, key: &str) -> ApiErr {
        ApiErr(s, key.to_string(), String::new())
    }
    pub fn msg(s: StatusCode, key: &str, msg: String) -> ApiErr {
        ApiErr(s, key.to_string(), msg)
    }
    pub fn unauth() -> ApiErr {
        ApiErr::new(StatusCode::UNAUTHORIZED, "err.unauthorized")
    }
    pub fn forbidden() -> ApiErr {
        ApiErr::new(StatusCode::FORBIDDEN, "err.forbidden")
    }
    pub fn not_found() -> ApiErr {
        ApiErr::new(StatusCode::NOT_FOUND, "err.not_found")
    }
    pub fn bad(key: &str) -> ApiErr {
        ApiErr::new(StatusCode::BAD_REQUEST, key)
    }
    pub fn archived() -> ApiErr {
        ApiErr::new(StatusCode::CONFLICT, "dd.err.archived")
    }
}

impl From<sqlx::Error> for ApiErr {
    fn from(e: sqlx::Error) -> ApiErr {
        match e {
            sqlx::Error::RowNotFound => ApiErr::not_found(),
            sqlx::Error::Database(ref d) if d.code().as_deref() == Some("23505") => {
                ApiErr::new(StatusCode::CONFLICT, "err.duplicate")
            }
            other => {
                tracing::error!("demoday db error: {other}");
                ApiErr::new(StatusCode::INTERNAL_SERVER_ERROR, "err.internal")
            }
        }
    }
}

impl IntoResponse for ApiErr {
    fn into_response(self) -> Response {
        let body = serde_json::json!({"error": self.1, "message": self.2});
        (self.0, Json(body)).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiErr>;

pub fn ok<T: Serialize>(v: T) -> Response {
    let mut r = Json(v).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub fn set_cookie(res: &mut Response, name: &str, token: &str, max_age_s: i64) {
    let secure = app::ssr::cookie_secure();
    let v = format!(
        "{name}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_s}{}",
        if secure { "; Secure" } else { "" }
    );
    if let Ok(h) = HeaderValue::from_str(&v) {
        res.headers_mut().append(header::SET_COOKIE, h);
    }
}

/// Coordinator of the current programme, without requiring a DemoDay yet.
pub struct CoordCtx(pub AuthCtx);

impl FromRequestParts<AppState> for CoordCtx {
    type Rejection = ApiErr;
    async fn from_request_parts(parts: &mut Parts, _st: &AppState) -> Result<Self, ApiErr> {
        let ctx = parts
            .extensions
            .get::<AuthCtx>()
            .cloned()
            .ok_or_else(ApiErr::unauth)?;
        if ctx.role != "coordinator" || ctx.org_id.is_none() {
            return Err(ApiErr::forbidden());
        }
        Ok(CoordCtx(ctx))
    }
}

/// Coordinator + the DemoDay of their current programme.
pub struct Coord {
    pub ctx: AuthCtx,
    pub ev: EventRow,
}

impl Coord {
    /// Archived programmes are read-only.
    pub fn writable(&self) -> ApiResult<()> {
        if self.ev.archived {
            Err(ApiErr::archived())
        } else {
            Ok(())
        }
    }
}

impl FromRequestParts<AppState> for Coord {
    type Rejection = ApiErr;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiErr> {
        let CoordCtx(ctx) = CoordCtx::from_request_parts(parts, st).await?;
        let program = ctx
            .program_id
            .ok_or_else(|| ApiErr::bad("err.no_program"))?;
        let ev = repo::event_for_program(&st.pool, program, ctx.org_id.unwrap_or(0))
            .await?
            .ok_or_else(|| ApiErr::new(StatusCode::NOT_FOUND, "dd.err.not_enabled"))?;
        Ok(Coord { ctx, ev })
    }
}

/// A juror signed in with a QR (cookie `mjj`), for an active programme.
pub struct JurorS {
    pub juror_id: i64,
    pub name: String,
    pub ev: EventRow,
}

pub async fn resolve_juror(st: &AppState, headers: &axum::http::HeaderMap) -> ApiResult<JurorS> {
    let tok = cookie_from_headers(headers, JUROR_COOKIE).ok_or_else(ApiErr::unauth)?;
    let row: Option<(i64, String, i64, i64)> = sqlx::query_as(
        "select j.id, j.display_name, j.event_id, s.last_seen_at from dd_juror_sessions s
           join dd_jurors j on j.id = s.juror_id
          where s.id = $1 and j.active",
    )
    .bind(token_hash(&tok))
    .fetch_optional(&st.pool)
    .await?;
    let (jid, name, event, seen) = row.ok_or_else(ApiErr::unauth)?;
    let now = now_ms();
    if now - seen > SESSION_MS {
        return Err(ApiErr::unauth());
    }
    let ev = repo::event_by_id(&st.pool, event)
        .await?
        .ok_or_else(ApiErr::unauth)?;
    if !ev.usable() {
        return Err(ApiErr::unauth());
    }
    if now - seen > 60_000 {
        let _ = sqlx::query("update dd_juror_sessions set last_seen_at = $2 where id = $1")
            .bind(token_hash(&tok))
            .bind(now)
            .execute(&st.pool)
            .await;
    }
    Ok(JurorS {
        juror_id: jid,
        name,
        ev,
    })
}

impl FromRequestParts<AppState> for JurorS {
    type Rejection = ApiErr;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiErr> {
        resolve_juror(st, &parts.headers).await
    }
}

/// A team signed in with its link / code (cookie `mjt`), for an active programme.
pub struct TeamS {
    pub team: repo::TeamRow,
    pub ev: EventRow,
}

pub async fn resolve_team(st: &AppState, headers: &axum::http::HeaderMap) -> ApiResult<TeamS> {
    let tok = cookie_from_headers(headers, TEAM_COOKIE).ok_or_else(ApiErr::unauth)?;
    let row: Option<(i64, i64, i64)> = sqlx::query_as(
        "select t.id, t.event_id, s.last_seen_at from dd_team_sessions s join dd_teams t on t.id = s.team_id
          where s.id = $1",
    )
    .bind(token_hash(&tok))
    .fetch_optional(&st.pool)
    .await?;
    let (tid, event, seen) = row.ok_or_else(ApiErr::unauth)?;
    if now_ms() - seen > SESSION_MS {
        return Err(ApiErr::unauth());
    }
    let ev = repo::event_by_id(&st.pool, event)
        .await?
        .ok_or_else(ApiErr::unauth)?;
    if !ev.usable() {
        return Err(ApiErr::unauth());
    }
    let team = repo::team(&st.pool, event, tid)
        .await?
        .ok_or_else(ApiErr::unauth)?;
    Ok(TeamS { team, ev })
}

impl FromRequestParts<AppState> for TeamS {
    type Rejection = ApiErr;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiErr> {
        resolve_team(st, &parts.headers).await
    }
}

/// Public base URL for links in QR codes: `PUBLIC_URL`, else the request host.
pub fn base_url(headers: &axum::http::HeaderMap) -> String {
    if let Ok(u) = std::env::var("PUBLIC_URL") {
        if !u.trim().is_empty() {
            return u.trim().trim_end_matches('/').to_string();
        }
    }
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("127.0.0.1");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|h| h.to_str().ok())
        .unwrap_or(if app::ssr::cookie_secure() {
            "https"
        } else {
            "http"
        });
    format!("{proto}://{host}")
}

pub fn router() -> Router<AppState> {
    let upload_limit = (files::MAX_UPLOAD_MB as usize + 1) * 1024 * 1024;
    Router::new()
        .route("/dd/ws", get(ws::handler))
        // public screens
        .route("/stage", get(public::legacy_screen))
        .route("/stage/demo", get(public::legacy_screen))
        .route("/timer", get(public::legacy_screen))
        .route("/speaker", get(public::legacy_screen))
        .route("/reveal", get(public::legacy_screen))
        .route("/dd/api/o/{slug}/state", get(public::state))
        .route("/dd/api/o/{slug}/pres/{id}", get(public::pres))
        .route("/dd/api/o/{slug}/slide", post(public::clicker))
        // jurors
        .route("/dd/api/j/{code}", get(juror::invite_info))
        .route("/dd/api/j/redeem", post(juror::redeem))
        .route("/dd/api/jp/{code}", get(juror::pick_info))
        .route("/dd/api/jp/redeem", post(juror::pick_redeem))
        .route("/dd/api/juror/state", get(juror::state))
        .route("/dd/api/juror/score", post(juror::score))
        .route("/dd/api/juror/logout", post(juror::logout))
        // teams
        .route("/dd/api/t/login", post(team::login))
        .route("/dd/api/team/state", get(team::state))
        .route("/dd/api/team/profile", post(team::profile))
        .route(
            "/dd/api/team/upload",
            post(team::upload).layer(DefaultBodyLimit::max(upload_limit)),
        )
        .route("/dd/api/team/file/{id}", get(team::file))
        .route("/dd/api/team/slide", post(team::slide))
        .route("/dd/api/team/logout", post(team::logout))
        // coordinator
        .route("/dd/api/admin/enable", post(admin::enable))
        .route("/dd/api/admin/state", get(admin::state))
        .route("/dd/api/admin/settings", post(admin::settings))
        .route("/dd/api/admin/criteria/save", post(admin::criterion_save))
        .route(
            "/dd/api/admin/criteria/delete",
            post(admin::criterion_delete),
        )
        .route("/dd/api/admin/criteria/move", post(admin::criterion_move))
        .route("/dd/api/admin/teams/save", post(admin::team_save))
        .route("/dd/api/admin/teams/delete", post(admin::team_delete))
        .route("/dd/api/admin/teams/move", post(admin::team_move))
        .route("/dd/api/admin/teams/code", post(admin::team_code))
        .route("/dd/api/admin/teams/import", post(admin::teams_import))
        .route(
            "/dd/api/admin/teams/upload/{id}",
            post(admin::team_upload).layer(DefaultBodyLimit::max(upload_limit)),
        )
        .route("/dd/api/admin/file/{id}", get(admin::file))
        .route("/dd/api/admin/jurors/add", post(admin::juror_add))
        .route("/dd/api/admin/jurors/invite", post(admin::juror_invite))
        .route("/dd/api/admin/jurors/save", post(admin::juror_save))
        .route("/dd/api/admin/jurors/delete", post(admin::juror_delete))
        .route("/dd/api/admin/jurors/bulk", post(admin::jurors_bulk))
        .route("/dd/api/admin/juror-pick", post(admin::juror_pick))
        .route("/dd/api/admin/stage/team", post(admin::stage_team))
        .route("/dd/api/admin/stage/step", post(admin::stage_step))
        .route("/dd/api/admin/stage/slide", post(admin::stage_slide))
        .route("/dd/api/admin/stage/mode", post(admin::stage_mode))
        .route("/dd/api/admin/timer", post(admin::timer))
        .route("/dd/api/admin/timer/adjust", post(admin::timer_adjust))
        .route("/dd/api/admin/lock", post(admin::lock))
        .route("/dd/api/admin/nudge", post(admin::nudge))
        .route("/dd/api/admin/reveal", post(admin::reveal))
        .route("/dd/api/admin/final-order", post(admin::final_order))
        .route("/dd/api/admin/history", get(admin::history))
        .route("/dd/api/admin/qr", get(admin::qr_sheet))
        .route("/dd/api/admin/results.xlsx", get(export::results_xlsx))
        .route("/dd/api/admin/history.xlsx", get(export::history_xlsx))
        .route("/dd/admin/results.html", get(export::results_html))
}
