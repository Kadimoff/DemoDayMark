//! Accounts: login, invites, settings, root (platform) actions.

use super::{log_activity, required, team_of};
use crate::ssr::auth::{self, hash_password, validate_new_password, verify_password};
use crate::ssr::{AppError, AppResult, AuthCtx};
use crate::types::{InviteInfo, Me, OrgRow};
use sqlx::PgPool;

pub async fn me(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Me> {
    let team = match ctx.program_id {
        Some(p) => team_of(pool, p, ctx.user_id).await?.map(|t| t.0),
        None => None,
    };
    Ok(Me {
        user_id: ctx.user_id,
        username: ctx.username.clone(),
        full_name: ctx.full_name.clone(),
        role: ctx.role.clone(),
        is_root: ctx.is_root,
        org_name: ctx.org_name.clone(),
        program_id: ctx.program_id,
        program_name: ctx.program_name.clone(),
        program_archived: ctx.program_archived,
        lang: ctx.lang.clone(),
        theme: ctx.theme.clone(),
        team_id: team,
    })
}

/// Returns (session token, landing path).
pub async fn login(pool: &PgPool, username: &str, password: &str) -> AppResult<(String, String)> {
    let uid = auth::check_login(pool, username, password).await?;
    let (role,): (String,) = sqlx::query_as("select role from users where id = $1")
        .bind(uid)
        .fetch_one(pool)
        .await?;
    let token = auth::create_session(pool, uid).await?;
    sqlx::query(
        "insert into activity_log (org_id, user_id, kind, subject) select org_id, id, 'login', '' from users where id = $1",
    )
    .bind(uid)
    .execute(pool)
    .await?;
    Ok((token, auth::home_for_role(&role).to_string()))
}

pub async fn change_password(
    pool: &PgPool,
    ctx: &AuthCtx,
    current: &str,
    new: &str,
) -> AppResult<()> {
    validate_new_password(new)?;
    let (hash,): (String,) = sqlx::query_as("select password_hash from users where id = $1")
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;
    if !verify_password(current, &hash) {
        return Err(AppError::Bad("err.bad_current_password"));
    }
    sqlx::query("update users set password_hash = $1 where id = $2")
        .bind(hash_password(new)?)
        .bind(ctx.user_id)
        .execute(pool)
        .await?;
    // close every other session of this user
    sqlx::query("delete from sessions where user_id = $1 and id <> $2")
        .bind(ctx.user_id)
        .bind(&ctx.session_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn set_prefs(pool: &PgPool, ctx: &AuthCtx, lang: &str, theme: &str) -> AppResult<()> {
    let lang = if lang == "en" { "en" } else { "az" };
    let theme = if theme == "dark" { "dark" } else { "light" };
    sqlx::query("update users set lang = $1, theme = $2 where id = $3")
        .bind(lang)
        .bind(theme)
        .bind(ctx.user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn switch_program(pool: &PgPool, ctx: &AuthCtx, program_id: i64) -> AppResult<()> {
    let org = ctx.org()?;
    let ok: Option<(i64,)> = if ctx.is_coordinator() {
        sqlx::query_as("select id from programs where id = $1 and org_id = $2")
            .bind(program_id)
            .bind(org)
            .fetch_optional(pool)
            .await?
    } else {
        sqlx::query_as(
            "select p.id from programs p join program_members pm on pm.program_id = p.id
              where p.id = $1 and p.org_id = $2 and pm.user_id = $3",
        )
        .bind(program_id)
        .bind(org)
        .bind(ctx.user_id)
        .fetch_optional(pool)
        .await?
    };
    ok.ok_or(AppError::NotFound)?;
    sqlx::query("update sessions set program_id = $1 where id = $2")
        .bind(program_id)
        .bind(&ctx.session_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub fn normalize_code(code: &str) -> String {
    code.trim()
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

#[derive(sqlx::FromRow)]
struct InviteRow {
    id: i64,
    program_id: i64,
    org_id: i64,
    org_name: String,
    program_name: String,
    role: String,
    team_id: Option<i64>,
    team: Option<String>,
}

async fn find_invite(pool: &PgPool, code: &str) -> AppResult<InviteRow> {
    sqlx::query_as(
        "select i.id, i.program_id, p.org_id, o.name as org_name, p.name as program_name, i.role, i.team_id,
                t.name as team
           from invites i join programs p on p.id = i.program_id join orgs o on o.id = p.org_id
           left join teams t on t.id = i.team_id
          where i.code = $1 and i.uses < i.max_uses and (i.expires_at is null or i.expires_at > now())
            and p.status = 'active' and o.active",
    )
    .bind(normalize_code(code))
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn invite_info(pool: &PgPool, code: &str) -> AppResult<InviteInfo> {
    let i = find_invite(pool, code).await?;
    Ok(InviteInfo {
        org_name: i.org_name,
        program_name: i.program_name,
        role: i.role,
        team: i.team,
    })
}

pub fn valid_username(u: &str) -> AppResult<String> {
    let u = u.trim().to_lowercase();
    if u.len() < 3
        || u.len() > 40
        || !u
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err(AppError::Bad("err.bad_username"));
    }
    Ok(u)
}

/// Register through an invite; returns (session token, landing path).
pub async fn join(
    pool: &PgPool,
    code: &str,
    full_name: &str,
    username: &str,
    password: &str,
) -> AppResult<(String, String)> {
    let inv = find_invite(pool, code).await?;
    let full_name = required(full_name, "err.name_required")?;
    let username = valid_username(username)?;
    validate_new_password(password)?;
    let hash = hash_password(password)?;
    let mut tx = pool.begin().await?;
    let (uid,): (i64,) = sqlx::query_as(
        "insert into users (org_id, username, full_name, password_hash, role) values ($1, $2, $3, $4, $5) returning id",
    )
    .bind(inv.org_id)
    .bind(&username)
    .bind(&full_name)
    .bind(&hash)
    .bind(&inv.role)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("err.username_taken"),
        o => o,
    })?;
    sqlx::query("insert into program_members (program_id, user_id, role) values ($1, $2, $3)")
        .bind(inv.program_id)
        .bind(uid)
        .bind(&inv.role)
        .execute(&mut *tx)
        .await?;
    if let Some(team) = inv.team_id {
        if inv.role == "participant" {
            sqlx::query("insert into team_members (team_id, user_id) values ($1, $2)")
                .bind(team)
                .bind(uid)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("insert into mentor_assignments (program_id, mentor_id, team_id) values ($1, $2, $3)")
                .bind(inv.program_id)
                .bind(uid)
                .bind(team)
                .execute(&mut *tx)
                .await?;
        }
    }
    sqlx::query("update invites set uses = uses + 1 where id = $1")
        .bind(inv.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into activity_log (org_id, program_id, user_id, kind, subject) values ($1, $2, $3, 'joined', $4)",
    )
    .bind(inv.org_id)
    .bind(inv.program_id)
    .bind(uid)
    .bind(&full_name)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let token = auth::create_session(pool, uid).await?;
    Ok((token, auth::home_for_role(&inv.role).to_string()))
}

// ---- root ----

pub async fn root_orgs(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Vec<OrgRow>> {
    ctx.require_root()?;
    let rows: Vec<(i64, String, String, bool, i64, i64)> = sqlx::query_as(
        "select o.id, o.slug, o.name, o.active,
                (select count(*) from programs p where p.org_id = o.id),
                (select count(*) from users u where u.org_id = o.id)
           from orgs o order by o.created_at, o.id",
    )
    .fetch_all(pool)
    .await?;
    let coords: Vec<(i64, String)> = sqlx::query_as(
        "select org_id, full_name || ' (' || username || ')' from users where role = 'coordinator' order by full_name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, slug, name, active, programs, users)| OrgRow {
            id,
            slug,
            name,
            active,
            coordinators: coords
                .iter()
                .filter(|c| c.0 == id)
                .map(|c| c.1.clone())
                .collect(),
            programs,
            users,
        })
        .collect())
}

pub fn valid_slug(s: &str) -> AppResult<String> {
    let s = s.trim().to_lowercase();
    if s.len() < 2
        || s.len() > 40
        || !s
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(AppError::Bad("err.bad_slug"));
    }
    Ok(s)
}

pub async fn root_create_org(
    pool: &PgPool,
    ctx: &AuthCtx,
    name: &str,
    slug: &str,
    coord_name: &str,
    coord_username: &str,
    coord_password: &str,
) -> AppResult<i64> {
    ctx.require_root()?;
    let name = required(name, "err.name_required")?;
    let slug = valid_slug(slug)?;
    let coord_name = required(coord_name, "err.name_required")?;
    let username = valid_username(coord_username)?;
    validate_new_password(coord_password)?;
    let hash = hash_password(coord_password)?;
    let mut tx = pool.begin().await?;
    let (org,): (i64,) =
        sqlx::query_as("insert into orgs (slug, name) values ($1, $2) returning id")
            .bind(&slug)
            .bind(&name)
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query(
        "insert into users (org_id, username, full_name, password_hash, role) values ($1, $2, $3, $4, 'coordinator')",
    )
    .bind(org)
    .bind(&username)
    .bind(&coord_name)
    .bind(&hash)
    .execute(&mut *tx)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("err.username_taken"),
        o => o,
    })?;
    tx.commit().await?;
    log_activity(pool, ctx, "org_created", &name).await;
    Ok(org)
}

pub async fn root_set_org_active(
    pool: &PgPool,
    ctx: &AuthCtx,
    org_id: i64,
    active: bool,
) -> AppResult<()> {
    ctx.require_root()?;
    let r = sqlx::query("update orgs set active = $1 where id = $2")
        .bind(active)
        .bind(org_id)
        .execute(pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    if !active {
        sqlx::query(
            "delete from sessions where user_id in (select id from users where org_id = $1)",
        )
        .bind(org_id)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Create or update the root account (idempotent; used at startup from env).
pub async fn ensure_root(pool: &PgPool, username: &str, password: &str) -> AppResult<()> {
    let username = valid_username(username)?;
    let exists: Option<(i64,)> =
        sqlx::query_as("select id from users where username = $1 and is_root")
            .bind(&username)
            .fetch_optional(pool)
            .await?;
    if exists.is_none() {
        sqlx::query(
            "insert into users (org_id, username, full_name, password_hash, role, is_root)
             values (null, $1, 'Platforma', $2, 'root', true)",
        )
        .bind(&username)
        .bind(hash_password(password)?)
        .execute(pool)
        .await?;
    }
    Ok(())
}
