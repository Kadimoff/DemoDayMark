//! Server-only code: state, auth context, errors, data services.

pub mod auth;
// F2 DemoDay (branch f2-demoday)
pub mod dd_rank;
// row tuples from `query_as` are intentionally inline
#[allow(clippy::type_complexity)]
pub mod svc;

use axum_like::*;
use leptos::prelude::*;
use sqlx::PgPool;

/// Small re-export module so the server crate and server functions agree on types.
mod axum_like {
    pub use http::request::Parts;
    pub use http::StatusCode;
}

pub use auth::AuthCtx;

#[derive(Clone)]
pub struct AppState {
    pub leptos_options: LeptosOptions,
    pub pool: PgPool,
    pub data_dir: std::path::PathBuf,
}

impl axum::extract::FromRef<AppState> for LeptosOptions {
    fn from_ref(s: &AppState) -> Self {
        s.leptos_options.clone()
    }
}

/// Domain errors; `code()` is an i18n key shown to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Unauthorized,
    Forbidden,
    NotFound,
    /// Invalid input; the string is an i18n key (`err.*`).
    Bad(&'static str),
    Conflict(&'static str),
    Internal(String),
}

impl AppError {
    pub fn status(&self) -> StatusCode {
        match self {
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::NotFound => StatusCode::NOT_FOUND,
            AppError::Bad(_) => StatusCode::BAD_REQUEST,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Unauthorized => "err.unauthorized",
            AppError::Forbidden => "err.forbidden",
            AppError::NotFound => "err.not_found",
            AppError::Bad(k) => k,
            AppError::Conflict(k) => k,
            AppError::Internal(_) => "err.internal",
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::RowNotFound => AppError::NotFound,
            sqlx::Error::Database(ref d) if d.code().as_deref() == Some("23505") => {
                AppError::Conflict("err.duplicate")
            }
            other => {
                tracing::error!("db error: {other}");
                AppError::Internal(other.to_string())
            }
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// Convert to a server function error and set the HTTP status of the response.
pub fn sfe(e: AppError) -> ServerFnError {
    if let Some(r) = use_context::<leptos_axum::ResponseOptions>() {
        r.set_status(e.status());
    }
    if let AppError::Internal(m) = &e {
        tracing::error!("internal: {m}");
    }
    ServerFnError::new(e.code())
}

pub fn state() -> Result<AppState, ServerFnError> {
    use_context::<AppState>().ok_or_else(|| ServerFnError::new("err.internal"))
}

pub fn pool() -> Result<PgPool, ServerFnError> {
    Ok(state()?.pool)
}

/// Auth context of the current request, if any (set by the server middleware).
pub fn auth_opt() -> Option<AuthCtx> {
    use_context::<Parts>().and_then(|p| p.extensions.get::<AuthCtx>().cloned())
}

pub fn auth() -> Result<AuthCtx, ServerFnError> {
    auth_opt().ok_or_else(|| sfe(AppError::Unauthorized))
}

/// Read a cookie from the current request.
pub fn request_cookie(name: &str) -> Option<String> {
    let parts = use_context::<Parts>()?;
    cookie_from_headers(&parts.headers, name)
}

pub fn cookie_from_headers(h: &http::HeaderMap, name: &str) -> Option<String> {
    for v in h.get_all(http::header::COOKIE) {
        let Ok(s) = v.to_str() else { continue };
        for kv in s.split(';') {
            let kv = kv.trim();
            if let Some((k, v)) = kv.split_once('=') {
                if k == name {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

pub fn set_cookie(value: String) {
    if let Some(r) = use_context::<leptos_axum::ResponseOptions>() {
        if let Ok(v) = http::HeaderValue::from_str(&value) {
            r.append_header(http::header::SET_COOKIE, v);
        }
    }
}

pub fn cookie_secure() -> bool {
    std::env::var("COOKIE_SECURE")
        .map(|v| v == "1")
        .unwrap_or(false)
}
