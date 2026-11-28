//! Passwords (argon2id), server-side sessions and the per-request auth context.

use super::{AppError, AppResult};
use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

pub const SESSION_COOKIE: &str = "msid";
pub const SESSION_DAYS: i64 = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct AuthCtx {
    pub session_id: String,
    pub user_id: i64,
    pub org_id: Option<i64>,
    pub org_name: String,
    /// Account role: root, coordinator, mentor, participant.
    pub role: String,
    pub is_root: bool,
    pub username: String,
    pub full_name: String,
    pub lang: String,
    pub theme: String,
    pub program_id: Option<i64>,
    pub program_name: String,
    pub program_archived: bool,
}

impl AuthCtx {
    pub fn is_coordinator(&self) -> bool {
        self.role == "coordinator"
    }
    pub fn is_mentor(&self) -> bool {
        self.role == "mentor"
    }
    pub fn is_participant(&self) -> bool {
        self.role == "participant"
    }
    pub fn org(&self) -> AppResult<i64> {
        self.org_id.ok_or(AppError::Forbidden)
    }
    /// Current programme (read access).
    pub fn program(&self) -> AppResult<i64> {
        self.program_id.ok_or(AppError::Bad("err.no_program"))
    }
    /// Current programme for writes: archived programmes are read-only.
    pub fn program_w(&self) -> AppResult<i64> {
        let p = self.program()?;
        if self.program_archived {
            return Err(AppError::Bad("err.archived"));
        }
        Ok(p)
    }
    pub fn require_coordinator(&self) -> AppResult<()> {
        if self.is_coordinator() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
    pub fn require_root(&self) -> AppResult<()> {
        if self.is_root {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
    /// Mentor or coordinator.
    pub fn require_reviewer(&self) -> AppResult<()> {
        if self.is_mentor() || self.is_coordinator() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

pub fn hash_password(pw: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(e.to_string()))
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

/// An argon2 PHC string (`$argon2id$v=19$m=..,t=..,p=..$salt$hash`) with
/// parameters the `argon2` crate accepts, so `verify_password` can check it.
/// Hashes of the old Node app (@node-rs/argon2) pass.
pub fn hash_is_usable(hash: &str) -> bool {
    let Ok(h) = PasswordHash::new(hash) else {
        return false;
    };
    matches!(h.algorithm.as_str(), "argon2id" | "argon2i" | "argon2d")
        && h.hash.is_some()
        && argon2::Params::try_from(&h).is_ok()
}

pub fn validate_new_password(pw: &str) -> AppResult<()> {
    if pw.chars().count() < 8 {
        return Err(AppError::Bad("err.password_short"));
    }
    Ok(())
}

pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn random_token(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

/// Human-friendly invite code (no ambiguous letters).
pub fn random_code(len: usize) -> String {
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut r = rand::thread_rng();
    (0..len)
        .map(|_| A[(r.next_u32() as usize) % A.len()] as char)
        .collect()
}

/// Create a session; returns the raw token for the cookie.
pub async fn create_session(pool: &PgPool, user_id: i64) -> AppResult<String> {
    let token = random_token(32);
    sqlx::query(
        "insert into sessions (id, user_id, expires_at) values ($1, $2, now() + make_interval(days => $3::int))",
    )
    .bind(token_hash(&token))
    .bind(user_id)
    .bind(SESSION_DAYS as i32)
    .execute(pool)
    .await?;
    Ok(token)
}

pub fn session_cookie(token: &str, secure: bool) -> String {
    format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_DAYS * 86400,
        if secure { "; Secure" } else { "" }
    )
}

pub fn clear_session_cookie() -> String {
    format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")
}

pub async fn delete_session(pool: &PgPool, token: &str) -> AppResult<()> {
    sqlx::query("delete from sessions where id = $1")
        .bind(token_hash(token))
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct SessRow {
    id: String,
    user_id: i64,
    program_id: Option<i64>,
    org_id: Option<i64>,
    org_name: Option<String>,
    role: String,
    is_root: bool,
    username: String,
    full_name: String,
    lang: String,
    theme: String,
}

/// Resolve a raw session token into an auth context (None if invalid/expired,
/// user inactive or org deactivated).
pub async fn resolve(pool: &PgPool, token: &str) -> AppResult<Option<AuthCtx>> {
    let row: Option<SessRow> = sqlx::query_as(
        "select s.id, s.user_id, s.program_id, u.org_id, o.name as org_name, u.role, u.is_root,
                u.username, u.full_name, u.lang, u.theme
           from sessions s
           join users u on u.id = s.user_id
           left join orgs o on o.id = u.org_id
          where s.id = $1 and s.expires_at > now() and u.active
            and (u.org_id is null or o.active)",
    )
    .bind(token_hash(token))
    .fetch_optional(pool)
    .await?;
    let Some(r) = row else { return Ok(None) };
    let (program_id, program_name, archived) =
        pick_program(pool, r.user_id, r.org_id, &r.role, r.program_id).await?;
    Ok(Some(AuthCtx {
        session_id: r.id,
        user_id: r.user_id,
        org_id: r.org_id,
        org_name: r.org_name.unwrap_or_default(),
        role: r.role,
        is_root: r.is_root,
        username: r.username,
        full_name: r.full_name,
        lang: r.lang,
        theme: r.theme,
        program_id,
        program_name,
        program_archived: archived,
    }))
}

/// The programme the user works in: the one chosen in the session if still
/// accessible, else the newest active one.
async fn pick_program(
    pool: &PgPool,
    user_id: i64,
    org_id: Option<i64>,
    role: &str,
    chosen: Option<i64>,
) -> AppResult<(Option<i64>, String, bool)> {
    let Some(org) = org_id else {
        return Ok((None, String::new(), false));
    };
    let row: Option<(i64, String, String)> = if role == "coordinator" {
        sqlx::query_as(
            "select id, name, status from programs where org_id = $1
              order by (id = coalesce($2, 0)) desc, (status = 'active') desc, created_at desc, id desc limit 1",
        )
        .bind(org)
        .bind(chosen)
        .fetch_optional(pool)
        .await?
    } else {
        sqlx::query_as(
            "select p.id, p.name, p.status from program_members pm join programs p on p.id = pm.program_id
              where pm.user_id = $1 and p.org_id = $2
              order by (p.id = coalesce($3, 0)) desc, (p.status = 'active') desc, p.created_at desc, p.id desc limit 1",
        )
        .bind(user_id)
        .bind(org)
        .bind(chosen)
        .fetch_optional(pool)
        .await?
    };
    Ok(match row {
        Some((id, name, status)) => (Some(id), name, status == "archived"),
        None => (None, String::new(), false),
    })
}

/// Check username + password; returns the user id when valid.
pub async fn check_login(pool: &PgPool, username: &str, password: &str) -> AppResult<i64> {
    let row: Option<(i64, String, bool, Option<bool>)> = sqlx::query_as(
        "select u.id, u.password_hash, u.active, o.active from users u left join orgs o on o.id = u.org_id
          where lower(u.username) = lower($1)",
    )
    .bind(username.trim())
    .fetch_optional(pool)
    .await?;
    match row {
        Some((id, hash, true, org_active)) if org_active.unwrap_or(true) => {
            if verify_password(password, &hash) {
                Ok(id)
            } else {
                Err(AppError::Bad("err.bad_login"))
            }
        }
        Some(_) => Err(AppError::Bad("err.bad_login")),
        None => {
            // same work as a real check to keep timing similar
            let _ = verify_password(password, "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHQ$2D0Cms6Pbf0CBk5gr2cQwsQYw7XIJGKEyzbVjuKzX4M");
            Err(AppError::Bad("err.bad_login"))
        }
    }
}

pub fn home_for_role(role: &str) -> &'static str {
    match role {
        "root" => "/root",
        "coordinator" => "/panel",
        "mentor" => "/review",
        _ => "/home",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let h = hash_password("correct horse").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password("correct horse", &h));
        assert!(!verify_password("wrong", &h));
        assert!(!verify_password("x", "not a hash"));
    }

    #[test]
    fn tokens_and_codes() {
        assert_eq!(random_token(32).len(), 64);
        assert_ne!(random_token(8), random_token(8));
        let c = random_code(8);
        assert_eq!(c.len(), 8);
        assert!(c
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit()));
        assert_eq!(token_hash("a").len(), 64);
        assert!(validate_new_password("short").is_err());
        assert!(validate_new_password("long enough").is_ok());
    }
}
