//! Tasks: lists, task page, start and hand-in (link, text, file).

use super::facts::{Facts, Owner, TaskFact};
use super::learn::task_row;
use super::{fmt_epoch, fmt_ts, log_activity, mentor_team_ids, opt_text, valid_url};
use crate::ssr::{AppError, AppResult, AuthCtx};
use crate::types::*;
use chrono::{DateTime, Utc};
use domain::task::TaskAction;
use sqlx::PgPool;
use std::collections::HashMap;

pub const MAX_UPLOAD_MB: u64 = 10;
pub const ALLOWED_EXT: &[&str] = &[
    "pdf", "png", "jpg", "jpeg", "zip", "pptx", "docx", "xlsx", "txt", "md",
];

pub async fn my_tasks(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Vec<TaskRow>> {
    let f = Facts::load(pool, ctx.program()?).await?;
    let mut rows: Vec<TaskRow> = f
        .tasks_for_user(ctx.user_id)
        .into_iter()
        .map(|(t, o)| task_row(&f, t, o))
        .collect();
    rows.sort_by_key(|r| (r.status == "accepted", r.due_ts.unwrap_or(i64::MAX)));
    Ok(rows)
}

/// Load the task and the caller's owner key (participants only).
pub async fn task_for_participant(
    pool: &PgPool,
    ctx: &AuthCtx,
    task_id: i64,
) -> AppResult<(Facts, TaskFact, Owner)> {
    let f = Facts::load(pool, ctx.program()?).await?;
    let t = f
        .tasks
        .iter()
        .find(|t| t.id == task_id)
        .cloned()
        .ok_or(AppError::NotFound)?;
    let o = f
        .owner_for_user(&t, ctx.user_id)
        .ok_or(AppError::NotFound)?;
    Ok((f, t, o))
}

pub async fn criteria(pool: &PgPool, rubric_id: Option<i64>) -> AppResult<Vec<CriterionDto>> {
    let Some(r) = rubric_id else {
        return Ok(vec![]);
    };
    let rows: Vec<(i64, String, i32, f64)> = sqlx::query_as(
        "select id, title, max_score, weight from rubric_criteria where rubric_id = $1 order by position, id",
    )
    .bind(r)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, max_score, weight)| CriterionDto {
            id,
            title,
            max_score,
            weight,
        })
        .collect())
}

/// Submissions of one owner for a task, newest first, each with its reviews.
pub async fn submissions_of(
    pool: &PgPool,
    task_id: i64,
    owner: Owner,
    crit: &[CriterionDto],
) -> AppResult<Vec<SubmissionDto>> {
    let (team, user) = owner.binds();
    let rows: Vec<(i64, i32, String, DateTime<Utc>, Option<DateTime<Utc>>, Option<String>, Option<String>, Option<String>, Option<i64>)> =
        sqlx::query_as(
            "select s.id, s.version, u.full_name, s.submitted_at, t.due_at, s.link, s.body, s.file_name, s.file_size
               from submissions s join users u on u.id = s.submitted_by join tasks t on t.id = s.task_id
              where s.task_id = $1 and s.owner_team_id is not distinct from $2 and s.owner_user_id is not distinct from $3
              order by s.version desc",
        )
        .bind(task_id)
        .bind(team)
        .bind(user)
        .fetch_all(pool)
        .await?;
    let ids: Vec<i64> = rows.iter().map(|r| r.0).collect();
    let mut reviews = reviews_for(pool, &ids, crit).await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, version, by, at, due, link, body, file_name, file_size)| SubmissionDto {
                id,
                version,
                by,
                at: fmt_ts(at),
                late: domain::task::is_late(due.map(|d| d.timestamp()), at.timestamp()),
                link,
                body,
                file_name,
                file_size,
                reviews: reviews.remove(&id).unwrap_or_default(),
            },
        )
        .collect())
}

pub async fn reviews_for(
    pool: &PgPool,
    submission_ids: &[i64],
    crit: &[CriterionDto],
) -> AppResult<HashMap<i64, Vec<ReviewDto>>> {
    let rows: Vec<(i64, String, DateTime<Utc>, String, Option<f64>, String, serde_json::Value)> = sqlx::query_as(
        "select r.submission_id, u.full_name, r.created_at, r.decision, r.total, r.comment, r.scores
           from reviews r join users u on u.id = r.reviewer_id where r.submission_id = any($1)
          order by r.created_at desc, r.id desc",
    )
    .bind(submission_ids)
    .fetch_all(pool)
    .await?;
    let mut out: HashMap<i64, Vec<ReviewDto>> = HashMap::new();
    for (sid, reviewer, at, decision, total, comment, scores) in rows {
        let scores = crit
            .iter()
            .filter_map(|c| {
                scores
                    .get(c.id.to_string())
                    .and_then(|v| v.as_i64())
                    .map(|s| (c.title.clone(), s as i32, c.max_score))
            })
            .collect();
        out.entry(sid).or_default().push(ReviewDto {
            reviewer,
            at: fmt_ts(at),
            decision,
            total,
            comment,
            scores,
        });
    }
    Ok(out)
}

pub async fn task_page(pool: &PgPool, ctx: &AuthCtx, task_id: i64) -> AppResult<TaskPage> {
    let p = ctx.program()?;
    let (title, description, kind, due, weight, rubric_id, submission_kind, team_name, user_name, created_by, created_at): (
        String,
        String,
        String,
        Option<DateTime<Utc>>,
        f64,
        Option<i64>,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        DateTime<Utc>,
    ) = sqlx::query_as(
        "select t.title, t.description, t.assignee_kind, t.due_at, t.weight, t.rubric_id, t.submission_kind,
                tm.name, u.full_name, cb.full_name, t.created_at
           from tasks t left join teams tm on tm.id = t.team_id left join users u on u.id = t.user_id
           left join users cb on cb.id = t.created_by
          where t.id = $1 and t.program_id = $2",
    )
    .bind(task_id)
    .bind(p)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;
    let crit = criteria(pool, rubric_id).await?;
    let created_by = created_by.unwrap_or_default();
    let created_at = fmt_ts(created_at);
    let owner_label = match kind.as_str() {
        "team" => team_name.unwrap_or_default(),
        "user" => user_name.unwrap_or_default(),
        _ => String::new(),
    };
    if ctx.is_participant() {
        let (f, t, o) = task_for_participant(pool, ctx, task_id).await?;
        let st = f.status(t.id, o);
        let subs = submissions_of(pool, task_id, o, &crit).await?;
        let row = super::learn::task_row(&f, &t, o);
        let team = match o {
            Owner::Team(tm) => Some(tm),
            Owner::User(u) => super::team_of(pool, p, u).await?.map(|x| x.0),
        };
        let mentors: Vec<(String,)> = sqlx::query_as(
            "select u.full_name from mentor_assignments ma join users u on u.id = ma.mentor_id
              where ma.team_id = $1 order by u.full_name",
        )
        .bind(team.unwrap_or(0))
        .fetch_all(pool)
        .await?;
        return Ok(TaskPage {
            soon: row.soon,
            created_by,
            created_at,
            mentors: mentors.into_iter().map(|m| m.0).collect(),
            can_edit: false,
            id: task_id,
            title,
            description,
            due: fmt_epoch(t.due_at),
            overdue: domain::task::is_overdue(t.due_at, f.now, st),
            weight,
            submission_kind,
            assignee_kind: kind,
            owner_label,
            status: st.code().into(),
            can_start: !ctx.program_archived && st.apply(TaskAction::Start).is_some(),
            can_submit: !ctx.program_archived && st.can_submit(),
            criteria: crit,
            submissions: subs,
            max_upload_mb: MAX_UPLOAD_MB,
        });
    }
    // mentors: only tasks that concern their teams
    if ctx.is_mentor() {
        let teams = mentor_team_ids(pool, p, ctx.user_id).await?;
        let (tid, uid): (Option<i64>, Option<i64>) =
            sqlx::query_as("select team_id, user_id from tasks where id = $1")
                .bind(task_id)
                .fetch_one(pool)
                .await?;
        let visible = match kind.as_str() {
            "team" => tid.map(|t| teams.contains(&t)).unwrap_or(false),
            "user" => match uid {
                Some(u) => super::team_of(pool, p, u)
                    .await?
                    .map(|t| teams.contains(&t.0))
                    .unwrap_or(false),
                None => false,
            },
            _ => true,
        };
        if !visible {
            return Err(AppError::NotFound);
        }
    }
    Ok(TaskPage {
        soon: false,
        created_by,
        created_at,
        mentors: vec![],
        can_edit: ctx.is_coordinator() && !ctx.program_archived,
        id: task_id,
        title,
        description,
        due: due.map(fmt_ts).unwrap_or_default(),
        overdue: false,
        weight,
        submission_kind,
        assignee_kind: kind,
        owner_label,
        status: String::new(),
        can_start: false,
        can_submit: false,
        criteria: crit,
        submissions: vec![],
        max_upload_mb: MAX_UPLOAD_MB,
    })
}

pub async fn start_task(pool: &PgPool, ctx: &AuthCtx, task_id: i64) -> AppResult<()> {
    if !ctx.is_participant() {
        return Err(AppError::Forbidden);
    }
    ctx.program_w()?;
    let (f, t, o) = task_for_participant(pool, ctx, task_id).await?;
    if f.status(t.id, o).apply(TaskAction::Start).is_none() {
        return Err(AppError::Bad("err.bad_transition"));
    }
    let (team, user) = o.binds();
    sqlx::query(
        "insert into task_starts (task_id, owner_team_id, owner_user_id, started_by) values ($1, $2, $3, $4) on conflict do nothing",
    )
    .bind(task_id)
    .bind(team)
    .bind(user)
    .bind(ctx.user_id)
    .execute(pool)
    .await?;
    log_activity(pool, ctx, "task_started", &t.title).await;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct FileMeta {
    pub name: String,
    pub path: String,
    pub size: i64,
    pub mime: String,
}

/// Safe file extension for an uploaded file name, if allowed.
pub fn allowed_extension(file_name: &str) -> Option<String> {
    let ext = file_name.rsplit_once('.')?.1.to_ascii_lowercase();
    ALLOWED_EXT.contains(&ext.as_str()).then_some(ext)
}

/// Check that the caller may hand in now; returns the owner and next version.
pub async fn prepare_submission(
    pool: &PgPool,
    ctx: &AuthCtx,
    task_id: i64,
) -> AppResult<(Owner, i32, String, String)> {
    if !ctx.is_participant() {
        return Err(AppError::Forbidden);
    }
    ctx.program_w()?;
    let (f, t, o) = task_for_participant(pool, ctx, task_id).await?;
    if !f.status(t.id, o).can_submit() {
        return Err(AppError::Bad("err.bad_transition"));
    }
    let (kind,): (String,) = sqlx::query_as("select submission_kind from tasks where id = $1")
        .bind(task_id)
        .fetch_one(pool)
        .await?;
    let version = f.owner_subs(t.id, o).map(|s| s.latest_version).unwrap_or(0) + 1;
    Ok((o, version, kind, t.title))
}

pub async fn create_submission(
    pool: &PgPool,
    ctx: &AuthCtx,
    task_id: i64,
    link: Option<String>,
    body: Option<String>,
    file: Option<FileMeta>,
) -> AppResult<i64> {
    let (owner, version, kind, title) = prepare_submission(pool, ctx, task_id).await?;
    let link = match opt_text(link) {
        Some(l) => Some(valid_url(&l)?),
        None => None,
    };
    let body = opt_text(body).map(|b| b.chars().take(20_000).collect::<String>());
    let ok = match kind.as_str() {
        "link" => link.is_some(),
        "text" => body.is_some(),
        "file" => file.is_some(),
        _ => link.is_some() || body.is_some() || file.is_some(),
    };
    if !ok {
        return Err(AppError::Bad(match kind.as_str() {
            "link" => "err.link_required",
            "text" => "err.text_required",
            "file" => "err.file_required",
            _ => "err.submission_empty",
        }));
    }
    let (team, user) = owner.binds();
    let (id,): (i64,) = sqlx::query_as(
        "insert into submissions (task_id, owner_team_id, owner_user_id, submitted_by, version, link, body,
                                  file_name, file_path, file_size, file_mime)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) returning id",
    )
    .bind(task_id)
    .bind(team)
    .bind(user)
    .bind(ctx.user_id)
    .bind(version)
    .bind(&link)
    .bind(&body)
    .bind(file.as_ref().map(|f| f.name.clone()))
    .bind(file.as_ref().map(|f| f.path.clone()))
    .bind(file.as_ref().map(|f| f.size))
    .bind(file.as_ref().map(|f| f.mime.clone()))
    .fetch_one(pool)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("err.bad_transition"),
        o => o,
    })?;
    log_activity(pool, ctx, "submitted", &format!("{title} (v{version})")).await;
    Ok(id)
}

/// May the caller see this submission? Returns (task_id, owner).
pub async fn submission_access(
    pool: &PgPool,
    ctx: &AuthCtx,
    submission_id: i64,
) -> AppResult<(i64, Owner)> {
    let p = ctx.program()?;
    let (task_id, team, user): (i64, Option<i64>, Option<i64>) = sqlx::query_as(
        "select s.task_id, s.owner_team_id, s.owner_user_id from submissions s join tasks t on t.id = s.task_id
          where s.id = $1 and t.program_id = $2",
    )
    .bind(submission_id)
    .bind(p)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;
    let owner = Owner::from_cols(team, user).ok_or(AppError::NotFound)?;
    let owner_team = match owner {
        Owner::Team(t) => Some(t),
        Owner::User(u) => super::team_of(pool, p, u).await?.map(|t| t.0),
    };
    let ok = if ctx.is_coordinator() {
        true
    } else if ctx.is_mentor() {
        let teams = mentor_team_ids(pool, p, ctx.user_id).await?;
        owner_team.map(|t| teams.contains(&t)).unwrap_or(false)
    } else {
        match owner {
            Owner::User(u) => u == ctx.user_id,
            Owner::Team(t) => super::team_of(pool, p, ctx.user_id).await?.map(|x| x.0) == Some(t),
        }
    };
    if !ok {
        return Err(AppError::NotFound);
    }
    Ok((task_id, owner))
}

/// File of a submission for download: (path, name, mime).
pub async fn submission_file(
    pool: &PgPool,
    ctx: &AuthCtx,
    submission_id: i64,
) -> AppResult<(String, String, String)> {
    submission_access(pool, ctx, submission_id).await?;
    let (path, name, mime): (Option<String>, Option<String>, Option<String>) =
        sqlx::query_as("select file_path, file_name, file_mime from submissions where id = $1")
            .bind(submission_id)
            .fetch_one(pool)
            .await?;
    match (path, name) {
        (Some(p), Some(n)) => Ok((
            p,
            n,
            mime.unwrap_or_else(|| "application/octet-stream".into()),
        )),
        _ => Err(AppError::NotFound),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions() {
        assert_eq!(allowed_extension("Pitch.PDF").as_deref(), Some("pdf"));
        assert_eq!(allowed_extension("a.exe"), None);
        assert_eq!(allowed_extension("noext"), None);
    }
}
