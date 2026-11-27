//! In-app notifications: new task, review result, deadline within 24 hours,
//! module approved, gate passed. Rows are per user; deadline reminders are
//! generated lazily (when the user loads the app) and de-duplicated by `ref_key`.

use super::facts::{Facts, Owner};
use super::fmt_ts;
use crate::ssr::{AppError, AppResult, AuthCtx};
use crate::types::NotificationDto;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

/// Insert one notice per user (errors are logged, never fail the action).
pub async fn push(
    pool: &PgPool,
    users: &[i64],
    program_id: Option<i64>,
    kind: &str,
    subject: &str,
    link: &str,
) {
    for u in users {
        let r = sqlx::query(
            "insert into notifications (user_id, program_id, kind, subject, link) values ($1, $2, $3, $4, $5)",
        )
        .bind(u)
        .bind(program_id)
        .bind(kind)
        .bind(subject)
        .bind(link)
        .execute(pool)
        .await;
        if let Err(e) = r {
            tracing::warn!("notification failed: {e}");
        }
    }
}

/// Users behind a task owner (team members or the person).
pub async fn owner_users(pool: &PgPool, owner: Owner) -> AppResult<Vec<i64>> {
    Ok(match owner {
        Owner::User(u) => vec![u],
        Owner::Team(t) => {
            let v: Vec<(i64,)> =
                sqlx::query_as("select user_id from team_members where team_id = $1")
                    .bind(t)
                    .fetch_all(pool)
                    .await?;
            v.into_iter().map(|x| x.0).collect()
        }
    })
}

/// Participants a task is assigned to.
pub async fn task_users(pool: &PgPool, program_id: i64, task_id: i64) -> AppResult<Vec<i64>> {
    let (kind, team, user): (String, Option<i64>, Option<i64>) = sqlx::query_as(
        "select assignee_kind, team_id, user_id from tasks where id = $1 and program_id = $2",
    )
    .bind(task_id)
    .bind(program_id)
    .fetch_one(pool)
    .await?;
    Ok(match kind.as_str() {
        "team" => owner_users(pool, Owner::Team(team.unwrap_or(0))).await?,
        "user" => user.into_iter().collect(),
        _ => {
            let v: Vec<(i64,)> = sqlx::query_as(
                "select user_id from program_members where program_id = $1 and role = 'participant'",
            )
            .bind(program_id)
            .fetch_all(pool)
            .await?;
            v.into_iter().map(|x| x.0).collect()
        }
    })
}

/// Create deadline reminders for tasks due within 24 hours that the user has
/// not handed in yet (once per task and owner).
pub async fn sync_deadlines(pool: &PgPool, ctx: &AuthCtx) -> AppResult<()> {
    if !ctx.is_participant() {
        return Ok(());
    }
    let Some(p) = ctx.program_id else {
        return Ok(());
    };
    let f = Facts::load(pool, p).await?;
    for (t, o) in f.tasks_for_user(ctx.user_id) {
        let Some(due) = t.due_at else { continue };
        if due < f.now || due - f.now > 24 * 3600 || !f.status(t.id, o).can_submit() {
            continue;
        }
        let key = format!("due:{}", t.id);
        sqlx::query(
            "insert into notifications (user_id, program_id, kind, subject, link, ref_key)
             values ($1, $2, 'deadline', $3, $4, $5) on conflict do nothing",
        )
        .bind(ctx.user_id)
        .bind(p)
        .bind(&t.title)
        .bind(format!("/tasks/{}", t.id))
        .bind(key)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn unread(pool: &PgPool, ctx: &AuthCtx) -> AppResult<i64> {
    let (n,): (i64,) = sqlx::query_as(
        "select count(*) from notifications where user_id = $1 and read_at is null
            and (program_id is null or program_id = $2)",
    )
    .bind(ctx.user_id)
    .bind(ctx.program_id.unwrap_or(0))
    .fetch_one(pool)
    .await?;
    Ok(n)
}

pub async fn list(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Vec<NotificationDto>> {
    sync_deadlines(pool, ctx).await?;
    let rows: Vec<(i64, String, String, String, DateTime<Utc>, bool)> = sqlx::query_as(
        "select id, kind, subject, link, created_at, read_at is not null from notifications
          where user_id = $1 and (program_id is null or program_id = $2)
          order by created_at desc, id desc limit 60",
    )
    .bind(ctx.user_id)
    .bind(ctx.program_id.unwrap_or(0))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, kind, subject, link, at, read)| NotificationDto {
            id,
            kind,
            subject,
            link,
            at: fmt_ts(at),
            read,
        })
        .collect())
}

/// Mark one notice (or all when `id` is None) as read. Only the owner's rows.
pub async fn mark_read(pool: &PgPool, ctx: &AuthCtx, id: Option<i64>) -> AppResult<()> {
    match id {
        Some(id) => {
            let r = sqlx::query(
                "update notifications set read_at = coalesce(read_at, now()) where id = $1 and user_id = $2",
            )
            .bind(id)
            .bind(ctx.user_id)
            .execute(pool)
            .await?;
            if r.rows_affected() == 0 {
                return Err(AppError::NotFound);
            }
        }
        None => {
            sqlx::query(
                "update notifications set read_at = now() where user_id = $1 and read_at is null",
            )
            .bind(ctx.user_id)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}
