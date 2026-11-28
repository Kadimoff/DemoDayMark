//! Data services. Every function takes the caller's [`AuthCtx`] and scopes
//! queries to the caller's organisation and current programme; ids from other
//! organisations behave exactly like missing rows (`NotFound`).

pub mod account;
pub mod admin;
pub mod facts;
pub mod learn;
pub mod notify;
pub mod public;
pub mod review;
pub mod tasks;

use super::{AppError, AppResult, AuthCtx};
use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use sqlx::PgPool;

/// Display time zone (Baku, UTC+4, no DST).
pub fn tz() -> FixedOffset {
    FixedOffset::east_opt(4 * 3600).unwrap()
}

pub fn fmt_ts(t: DateTime<Utc>) -> String {
    t.with_timezone(&tz()).format("%d.%m.%Y %H:%M").to_string()
}

pub fn fmt_epoch(ts: Option<i64>) -> String {
    ts.and_then(|s| DateTime::<Utc>::from_timestamp(s, 0))
        .map(fmt_ts)
        .unwrap_or_default()
}

/// Parse `<input type="datetime-local">` (Baku time) into UTC.
pub fn parse_local_dt(s: &str) -> Option<DateTime<Utc>> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let n = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M"))
        .ok()?;
    tz().from_local_datetime(&n)
        .single()
        .map(|d| d.with_timezone(&Utc))
}

pub fn now_epoch() -> i64 {
    Utc::now().timestamp()
}

/// Non-empty trimmed text, else a `Bad(key)` error.
pub fn required(s: &str, key: &'static str) -> AppResult<String> {
    let t = s.trim();
    if t.is_empty() {
        Err(AppError::Bad(key))
    } else {
        Ok(t.chars().take(4000).collect())
    }
}

pub fn opt_text(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Accept only http(s) links.
pub fn valid_url(s: &str) -> AppResult<String> {
    let t = s.trim();
    if (t.starts_with("https://") || t.starts_with("http://"))
        && t.len() < 2000
        && !t.contains(char::is_whitespace)
    {
        Ok(t.to_string())
    } else {
        Err(AppError::Bad("err.bad_url"))
    }
}

pub async fn log_activity(pool: &PgPool, ctx: &AuthCtx, kind: &str, subject: &str) {
    let r = sqlx::query(
        "insert into activity_log (org_id, program_id, user_id, kind, subject) values ($1, $2, $3, $4, $5)",
    )
    .bind(ctx.org_id)
    .bind(ctx.program_id)
    .bind(ctx.user_id)
    .bind(kind)
    .bind(subject)
    .execute(pool)
    .await;
    if let Err(e) = r {
        tracing::warn!("activity log failed: {e}");
    }
}

/// The user's team in a programme.
pub async fn team_of(
    pool: &PgPool,
    program_id: i64,
    user_id: i64,
) -> AppResult<Option<(i64, String)>> {
    Ok(sqlx::query_as(
        "select t.id, t.name from team_members tm join teams t on t.id = tm.team_id
          where t.program_id = $1 and tm.user_id = $2 limit 1",
    )
    .bind(program_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?)
}

/// Teams a mentor is assigned to in a programme.
pub async fn mentor_team_ids(
    pool: &PgPool,
    program_id: i64,
    mentor_id: i64,
) -> AppResult<Vec<i64>> {
    let v: Vec<(i64,)> = sqlx::query_as(
        "select team_id from mentor_assignments where program_id = $1 and mentor_id = $2",
    )
    .bind(program_id)
    .bind(mentor_id)
    .fetch_all(pool)
    .await?;
    Ok(v.into_iter().map(|x| x.0).collect())
}

/// Is `user_id` a member of the caller's current programme? (org scoped)
pub async fn ensure_member(pool: &PgPool, ctx: &AuthCtx, user_id: i64) -> AppResult<String> {
    let p = ctx.program()?;
    let r: Option<(String,)> = sqlx::query_as(
        "select pm.role from program_members pm join users u on u.id = pm.user_id
          where pm.program_id = $1 and pm.user_id = $2 and u.org_id = $3",
    )
    .bind(p)
    .bind(user_id)
    .bind(ctx.org()?)
    .fetch_optional(pool)
    .await?;
    r.map(|x| x.0).ok_or(AppError::NotFound)
}

/// Is the team part of the caller's programme?
pub async fn ensure_team(pool: &PgPool, ctx: &AuthCtx, team_id: i64) -> AppResult<String> {
    let p = ctx.program()?;
    let r: Option<(String,)> =
        sqlx::query_as("select name from teams where id = $1 and program_id = $2")
            .bind(team_id)
            .bind(p)
            .fetch_optional(pool)
            .await?;
    r.map(|x| x.0).ok_or(AppError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_time_parsing() {
        let d = parse_local_dt("2026-12-01T18:00").unwrap();
        assert_eq!(d.to_rfc3339(), "2026-12-01T14:00:00+00:00");
        assert_eq!(fmt_ts(d), "01.12.2026 18:00");
        assert!(parse_local_dt("").is_none());
        assert!(parse_local_dt("garbage").is_none());
    }

    #[test]
    fn urls() {
        assert!(valid_url("https://example.com/x").is_ok());
        assert!(valid_url("javascript:alert(1)").is_err());
        assert!(valid_url("https://a b").is_err());
    }
}
