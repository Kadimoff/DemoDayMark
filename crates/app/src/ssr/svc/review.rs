//! Mentor review: queue, review page, rubric scoring, practical verification.

use super::facts::Owner;
use super::tasks::{criteria, reviews_for, submission_access, submissions_of};
use super::{fmt_ts, log_activity, mentor_team_ids};
use crate::ssr::{AppError, AppResult, AuthCtx};
use crate::types::*;
use chrono::{DateTime, Utc};
use domain::rubric::{self, Criterion, RubricError};
use domain::task::{TaskAction, TaskStatus};
use sqlx::PgPool;

/// Teams the caller reviews: assigned teams for mentors, all for coordinators.
async fn review_teams(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Vec<(i64, String)>> {
    ctx.require_reviewer()?;
    let p = ctx.program()?;
    let all: Vec<(i64, String)> =
        sqlx::query_as("select id, name from teams where program_id = $1 order by name")
            .bind(p)
            .fetch_all(pool)
            .await?;
    if ctx.is_coordinator() {
        return Ok(all);
    }
    let mine = mentor_team_ids(pool, p, ctx.user_id).await?;
    Ok(all.into_iter().filter(|t| mine.contains(&t.0)).collect())
}

pub async fn review_queue(pool: &PgPool, ctx: &AuthCtx) -> AppResult<ReviewQueue> {
    let teams = review_teams(pool, ctx).await?;
    let p = ctx.program()?;
    let team_ids: Vec<i64> = teams.iter().map(|t| t.0).collect();
    let all = ctx.is_coordinator();
    // latest version per owner, with its latest decision
    let rows: Vec<(i64, i64, String, Option<String>, Option<String>, i32, DateTime<Utc>, Option<DateTime<Utc>>, Option<String>, String, bool, bool, bool)> =
        sqlx::query_as(
            "select s.id, t.id, t.title, tm.name, u.full_name, s.version, s.submitted_at, t.due_at,
                    (select r.decision from reviews r where r.submission_id = s.id order by r.created_at desc, r.id desc limit 1),
                    sb.full_name, s.link is not null, s.body is not null, s.file_name is not null
               from submissions s join tasks t on t.id = s.task_id
               join users sb on sb.id = s.submitted_by
               left join teams tm on tm.id = s.owner_team_id
               left join users u on u.id = s.owner_user_id
               left join team_members utm on utm.user_id = s.owner_user_id
                    and utm.team_id in (select id from teams where program_id = $1)
              where t.program_id = $1
                and s.version = (select max(s2.version) from submissions s2 where s2.task_id = s.task_id
                                  and s2.owner_team_id is not distinct from s.owner_team_id
                                  and s2.owner_user_id is not distinct from s.owner_user_id)
                and ($2 or s.owner_team_id = any($3) or utm.team_id = any($3))
              order by s.submitted_at",
        )
        .bind(p)
        .bind(all)
        .bind(&team_ids)
        .fetch_all(pool)
        .await?;
    let mut waiting = Vec::new();
    let mut done = Vec::new();
    let now = chrono::Utc::now();
    for (
        sid,
        tid,
        title,
        team,
        user,
        version,
        at,
        due,
        decision,
        by,
        has_link,
        has_text,
        has_file,
    ) in rows
    {
        let item = QueueItem {
            submission_id: sid,
            task_id: tid,
            task_title: title,
            owner: team.or(user).unwrap_or_default(),
            by,
            waiting_h: (now - at).num_hours().max(0),
            kinds: (has_link, has_text, has_file),
            version,
            at: fmt_ts(at),
            late: domain::task::is_late(due.map(|d| d.timestamp()), at.timestamp()),
            decision: decision.clone(),
        };
        if decision.is_none() {
            waiting.push(item);
        } else {
            done.push(item);
        }
    }
    done.reverse();
    done.truncate(15);
    let practicals: Vec<(i64, String, i64, String, Option<String>, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        "select u.id, u.full_name, m.id, m.title, mp.practical_text, mp.practical_url, mp.started_at
           from module_progress mp join modules m on m.id = mp.module_id join users u on u.id = mp.user_id
           left join team_members tm on tm.user_id = u.id and tm.team_id in (select id from teams where program_id = $1)
          where m.program_id = $1 and mp.status = 'pending' and ($2 or tm.team_id = any($3))
          order by mp.started_at",
    )
    .bind(p)
    .bind(all)
    .bind(&team_ids)
    .fetch_all(pool)
    .await?;
    let f = super::facts::Facts::load(pool, p).await?;
    let teams = teams
        .into_iter()
        .map(|(id, name)| {
            let h = f.heat(id);
            let share = if h.is_empty() {
                0.0
            } else {
                h.iter().sum::<f64>() / h.len() as f64
            };
            (id, name, share)
        })
        .collect();
    Ok(ReviewQueue {
        waiting,
        done,
        practicals: practicals
            .into_iter()
            .map(
                |(user_id, user_name, module_id, module_title, text, url, at)| PracticalItem {
                    user_id,
                    user_name,
                    module_id,
                    module_title,
                    text: text.unwrap_or_default(),
                    url,
                    at: fmt_ts(at),
                },
            )
            .collect(),
        teams,
    })
}

pub async fn review_page(
    pool: &PgPool,
    ctx: &AuthCtx,
    submission_id: i64,
) -> AppResult<ReviewPage> {
    ctx.require_reviewer()?;
    let (task_id, owner) = submission_access(pool, ctx, submission_id).await?;
    let (title, desc, rubric_id): (String, String, Option<i64>) =
        sqlx::query_as("select title, description, rubric_id from tasks where id = $1")
            .bind(task_id)
            .fetch_one(pool)
            .await?;
    let crit = criteria(pool, rubric_id).await?;
    let mut history = submissions_of(pool, task_id, owner, &crit).await?;
    let pos = history
        .iter()
        .position(|s| s.id == submission_id)
        .ok_or(AppError::NotFound)?;
    let submission = history.remove(pos);
    let owner_name: (String,) = match owner {
        Owner::Team(t) => {
            sqlx::query_as("select name from teams where id = $1")
                .bind(t)
                .fetch_one(pool)
                .await?
        }
        Owner::User(u) => {
            sqlx::query_as("select full_name from users where id = $1")
                .bind(u)
                .fetch_one(pool)
                .await?
        }
    };
    let latest = history.iter().all(|s| s.version < submission.version);
    let can_review = latest && submission.reviews.is_empty() && !ctx.program_archived;
    Ok(ReviewPage {
        threshold: None,
        submission,
        task_id,
        task_title: title,
        task_description: desc,
        owner: owner_name.0,
        criteria: crit,
        history,
        can_review,
    })
}

pub async fn submit_review(
    pool: &PgPool,
    ctx: &AuthCtx,
    submission_id: i64,
    scores: Vec<ScoreInput>,
    comment: String,
    accept: bool,
) -> AppResult<()> {
    ctx.require_reviewer()?;
    ctx.program_w()?;
    let page = review_page(pool, ctx, submission_id).await?;
    // status machine: only a submitted (unreviewed, latest) version can be reviewed
    let status = if page.can_review {
        TaskStatus::Submitted
    } else {
        TaskStatus::Accepted
    };
    let action = if accept {
        TaskAction::Accept
    } else {
        TaskAction::RequestRevision
    };
    if status.apply(action).is_none() {
        return Err(AppError::Bad("err.bad_transition"));
    }
    let crit: Vec<Criterion> = page
        .criteria
        .iter()
        .map(|c| Criterion {
            id: c.id,
            max_score: c.max_score,
            weight: c.weight,
        })
        .collect();
    let pairs: Vec<(i64, i32)> = scores.iter().map(|s| (s.criterion_id, s.score)).collect();
    let total = if crit.is_empty() {
        None
    } else {
        Some(rubric::aggregate(&crit, &pairs).map_err(|e| match e {
            RubricError::Missing(_) => AppError::Bad("err.score_missing"),
            RubricError::OutOfRange { .. } => AppError::Bad("err.score_range"),
            RubricError::Unknown(_) => AppError::Bad("err.score_unknown"),
            RubricError::Empty => AppError::Bad("err.score_missing"),
        })?)
    };
    let comment = comment.trim().chars().take(5000).collect::<String>();
    if !accept && comment.is_empty() {
        return Err(AppError::Bad("err.comment_required"));
    }
    let json: serde_json::Map<String, serde_json::Value> = pairs
        .iter()
        .map(|(c, s)| (c.to_string(), serde_json::Value::from(*s)))
        .collect();
    sqlx::query(
        "insert into reviews (submission_id, reviewer_id, scores, total, comment, decision) values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(submission_id)
    .bind(ctx.user_id)
    .bind(serde_json::Value::Object(json))
    .bind(total)
    .bind(&comment)
    .bind(if accept { "accepted" } else { "revise" })
    .execute(pool)
    .await?;
    log_activity(
        pool,
        ctx,
        if accept {
            "review_accepted"
        } else {
            "review_revise"
        },
        &format!("{}: {}", page.task_title, page.owner),
    )
    .await;
    let (_, owner) = submission_access(pool, ctx, submission_id).await?;
    let users = super::notify::owner_users(pool, owner).await?;
    super::notify::push(
        pool,
        &users,
        ctx.program_id,
        if accept {
            "review_accepted"
        } else {
            "review_revise"
        },
        &page.task_title,
        &format!("/tasks/{}", page.task_id),
    )
    .await;
    Ok(())
}

pub async fn verify_practical(
    pool: &PgPool,
    ctx: &AuthCtx,
    user_id: i64,
    module_id: i64,
    approve: bool,
) -> AppResult<()> {
    ctx.require_reviewer()?;
    ctx.program_w()?;
    let q = review_queue(pool, ctx).await?;
    let item = q
        .practicals
        .iter()
        .find(|x| x.user_id == user_id && x.module_id == module_id)
        .ok_or(AppError::NotFound)?;
    if approve {
        sqlx::query(
            "update module_progress set status = 'done', completed_at = now(), verified_by = $1
              where user_id = $2 and module_id = $3 and status = 'pending'",
        )
        .bind(ctx.user_id)
        .bind(user_id)
        .bind(module_id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "update module_progress set status = 'in_progress' where user_id = $1 and module_id = $2 and status = 'pending'",
        )
        .bind(user_id)
        .bind(module_id)
        .execute(pool)
        .await?;
    }
    log_activity(
        pool,
        ctx,
        if approve {
            "practical_ok"
        } else {
            "practical_back"
        },
        &format!("{}: {}", item.module_title, item.user_name),
    )
    .await;
    super::notify::push(
        pool,
        &[user_id],
        ctx.program_id,
        if approve {
            "module_approved"
        } else {
            "module_back"
        },
        &item.module_title,
        &format!("/modules/{module_id}"),
    )
    .await;
    Ok(())
}

/// Used by tests and the review page: reviews of one submission.
pub async fn reviews_of(pool: &PgPool, submission_id: i64) -> AppResult<Vec<ReviewDto>> {
    Ok(reviews_for(pool, &[submission_id], &[])
        .await?
        .remove(&submission_id)
        .unwrap_or_default())
}
