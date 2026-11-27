//! Coordinator: dashboard, programmes, map editor, tasks, people, invites, exports.

use super::facts::Facts;
use super::learn::recent_activity;
use super::{ensure_member, ensure_team, fmt_epoch, log_activity, parse_local_dt, required};
use crate::ssr::auth::random_code;
use crate::ssr::{AppError, AppResult, AuthCtx};
use crate::types::*;
use chrono::NaiveDate;
use sqlx::PgPool;

fn coord(ctx: &AuthCtx) -> AppResult<i64> {
    ctx.require_coordinator()?;
    ctx.program()
}

fn coord_w(ctx: &AuthCtx) -> AppResult<i64> {
    ctx.require_coordinator()?;
    ctx.program_w()
}

pub const INACTIVE_DAYS: i64 = 7;

pub async fn dashboard(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Dashboard> {
    let p = coord(ctx)?;
    let f = Facts::load(pool, p).await?;
    let (mentors,): (i64,) = sqlx::query_as(
        "select count(*) from program_members where program_id = $1 and role = 'mentor'",
    )
    .bind(p)
    .fetch_one(pool)
    .await?;
    let mut waiting = 0i64;
    for s in f.subs.values() {
        if s.latest_id.is_some() && s.latest_decision.is_none() {
            waiting += 1;
        }
    }
    let mut at_risk = Vec::new();
    for ((kind, id), n) in f.overdue_by_owner() {
        let name = if kind == 0 {
            f.team_name(id).unwrap_or_default()
        } else {
            f.participants
                .iter()
                .find(|p| p.0 == id)
                .map(|p| p.1.clone())
                .unwrap_or_default()
        };
        at_risk.push(RiskRow {
            kind: if kind == 0 {
                "team".into()
            } else {
                "user".into()
            },
            id,
            name,
            reason: "risk.overdue".into(),
            detail: n.to_string(),
        });
    }
    let cutoff = f.now - INACTIVE_DAYS * 86400;
    for (uid, name) in &f.participants {
        let last = f.last_activity.get(uid).copied();
        if last.map(|t| t < cutoff).unwrap_or(true) {
            at_risk.push(RiskRow {
                kind: "user".into(),
                id: *uid,
                name: name.clone(),
                reason: "risk.inactive".into(),
                detail: last.map(|t| fmt_epoch(Some(t))).unwrap_or_default(),
            });
        }
    }
    Ok(Dashboard {
        program_name: ctx.program_name.clone(),
        participants: f.participants.len() as i64,
        teams: f.teams.len() as i64,
        mentors,
        modules: f.modules.len() as i64,
        tasks: f.tasks.len() as i64,
        waiting_reviews: waiting,
        heat_modules: f.modules.iter().map(|m| (m.id, m.title.clone())).collect(),
        heat_rows: f
            .teams
            .iter()
            .map(|(id, n)| (*id, n.clone(), f.heat(*id)))
            .collect(),
        at_risk,
        recent: recent_activity(pool, p, None, 20).await?,
    })
}

// ---- programmes ----

pub async fn programs(pool: &PgPool, ctx: &AuthCtx) -> AppResult<ProgramsData> {
    ctx.require_coordinator()?;
    let org = ctx.org()?;
    let rows: Vec<(
        i64,
        String,
        String,
        Option<NaiveDate>,
        Option<NaiveDate>,
        String,
        serde_json::Value,
    )> = sqlx::query_as(
        "select id, name, kind, starts_on, ends_on, status, weights from programs where org_id = $1
              order by (status = 'active') desc, created_at desc, id desc",
    )
    .bind(org)
    .fetch_all(pool)
    .await?;
    let weights = rows
        .iter()
        .find(|r| Some(r.0) == ctx.program_id)
        .and_then(|r| serde_json::from_value(r.6.clone()).ok())
        .unwrap_or_default();
    let d = |x: Option<NaiveDate>| {
        x.map(|d| d.format("%d.%m.%Y").to_string())
            .unwrap_or_default()
    };
    Ok(ProgramsData {
        programs: rows
            .into_iter()
            .map(|(id, name, kind, s, e, status, _)| ProgramDto {
                current: Some(id) == ctx.program_id,
                id,
                name,
                kind,
                starts_on: d(s),
                ends_on: d(e),
                status,
            })
            .collect(),
        weights,
    })
}

pub async fn create_program(
    pool: &PgPool,
    ctx: &AuthCtx,
    name: &str,
    kind: &str,
    starts_on: &str,
    ends_on: &str,
) -> AppResult<i64> {
    ctx.require_coordinator()?;
    let org = ctx.org()?;
    let name = required(name, "err.name_required")?;
    let kind = match kind {
        "incubation" | "acceleration" | "hackathon" | "practicum" | "bootcamp" => kind,
        _ => "incubation",
    };
    let pd = |s: &str| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok();
    let (id,): (i64,) = sqlx::query_as(
        "insert into programs (org_id, name, kind, starts_on, ends_on) values ($1, $2, $3, $4, $5) returning id",
    )
    .bind(org)
    .bind(&name)
    .bind(kind)
    .bind(pd(starts_on))
    .bind(pd(ends_on))
    .fetch_one(pool)
    .await?;
    sqlx::query(
        "insert into program_members (program_id, user_id, role) values ($1, $2, 'coordinator')",
    )
    .bind(id)
    .bind(ctx.user_id)
    .execute(pool)
    .await?;
    // default skills so the map editor is usable right away
    for (i, (code, az, en)) in DEFAULT_SKILLS.iter().enumerate() {
        sqlx::query("insert into skills (program_id, code, name_az, name_en, position) values ($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(code)
            .bind(az)
            .bind(en)
            .bind(i as i32)
            .execute(pool)
            .await?;
    }
    super::account::switch_program(pool, ctx, id).await?;
    log_activity(pool, ctx, "program_created", &name).await;
    Ok(id)
}

pub const DEFAULT_SKILLS: &[(&str, &str, &str)] = &[
    ("product", "Məhsul", "Product"),
    ("business", "Biznes model", "Business model"),
    ("tech", "Texniki icra", "Technical delivery"),
    ("data_ai", "Data və AI", "Data and AI"),
    ("pitch", "Təqdimat", "Pitching"),
    ("team", "Komanda işi", "Teamwork"),
];

pub async fn set_program_status(
    pool: &PgPool,
    ctx: &AuthCtx,
    program_id: i64,
    archived: bool,
) -> AppResult<()> {
    ctx.require_coordinator()?;
    let r = sqlx::query("update programs set status = $1 where id = $2 and org_id = $3")
        .bind(if archived { "archived" } else { "active" })
        .bind(program_id)
        .bind(ctx.org()?)
        .execute(pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn set_weights(pool: &PgPool, ctx: &AuthCtx, w: Weights) -> AppResult<()> {
    let p = coord_w(ctx)?;
    for v in [w.module_xp, w.task_quality, w.on_time, w.demoday] {
        if !v.is_finite() || !(0.0..=100.0).contains(&v) {
            return Err(AppError::Bad("err.bad_weights"));
        }
    }
    if w.module_xp + w.task_quality + w.on_time + w.demoday <= 0.0 {
        return Err(AppError::Bad("err.bad_weights"));
    }
    sqlx::query("update programs set weights = $1 where id = $2")
        .bind(serde_json::to_value(w).unwrap())
        .bind(p)
        .execute(pool)
        .await?;
    log_activity(pool, ctx, "weights_changed", "").await;
    Ok(())
}

// ---- map editor ----

pub async fn map_admin(pool: &PgPool, ctx: &AuthCtx) -> AppResult<MapAdmin> {
    let p = coord(ctx)?;
    let skills: Vec<(i64, String, String, String)> = sqlx::query_as(
        "select id, code, name_az, name_en from skills where program_id = $1 order by position, id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let tracks = super::learn::tracks(pool, p).await?;
    let mods: Vec<(i64, i64, String, String, String, i32, i32, i32, String)> = sqlx::query_as(
        "select m.id, m.track_id, t.name, m.title, m.summary, m.xp, m.pos_x, m.pos_y, m.check_kind
           from modules m join tracks t on t.id = m.track_id where m.program_id = $1 order by t.position, m.pos_y, m.pos_x, m.id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let pre: Vec<(i64, i64, String)> = sqlx::query_as(
        "select mp.module_id, mp.prereq_id, m2.title from module_prereqs mp join modules m on m.id = mp.module_id
           join modules m2 on m2.id = mp.prereq_id where m.program_id = $1 order by m2.title",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let items: Vec<(i64, i64, String, String)> = sqlx::query_as(
        "select i.module_id, i.id, i.kind, i.title from module_items i join modules m on m.id = i.module_id
          where m.program_id = $1 order by i.position, i.id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let sw: Vec<(i64, i64, String, String, f64)> = sqlx::query_as(
        "select w.module_id, w.skill_id, s.name_az, s.name_en, w.weight from module_skill_weights w
           join skills s on s.id = w.skill_id join modules m on m.id = w.module_id where m.program_id = $1
          order by s.position",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let en = ctx.lang == "en";
    Ok(MapAdmin {
        skills: skills
            .into_iter()
            .map(|(id, code, az, e)| SkillDto {
                id,
                code,
                name: if en { e } else { az },
            })
            .collect(),
        tracks,
        modules: mods
            .into_iter()
            .map(
                |(id, track_id, track, title, summary, xp, x, y, check_kind)| AdminModule {
                    id,
                    track_id,
                    track,
                    title,
                    summary,
                    xp,
                    x,
                    y,
                    check_kind,
                    prereqs: pre
                        .iter()
                        .filter(|r| r.0 == id)
                        .map(|r| (r.1, r.2.clone()))
                        .collect(),
                    items: items
                        .iter()
                        .filter(|r| r.0 == id)
                        .map(|r| AdminItem {
                            id: r.1,
                            kind: r.2.clone(),
                            title: r.3.clone(),
                        })
                        .collect(),
                    skill_weights: sw
                        .iter()
                        .filter(|r| r.0 == id)
                        .map(|r| (r.1, if en { r.3.clone() } else { r.2.clone() }, r.4))
                        .collect(),
                },
            )
            .collect(),
    })
}

pub async fn add_track(pool: &PgPool, ctx: &AuthCtx, name: &str) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    let name = required(name, "err.name_required")?;
    let (id,): (i64,) = sqlx::query_as(
        "insert into tracks (program_id, name, color, position)
         values ($1, $2, chr(97 + ((select count(*) from tracks where program_id = $1)::int % 6)),
                 (select coalesce(max(position), 0) + 1 from tracks where program_id = $1)) returning id",
    )
    .bind(p)
    .bind(&name)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

async fn track_in_program(pool: &PgPool, p: i64, track_id: i64) -> AppResult<()> {
    let r: Option<(i64,)> =
        sqlx::query_as("select id from tracks where id = $1 and program_id = $2")
            .bind(track_id)
            .bind(p)
            .fetch_optional(pool)
            .await?;
    r.map(|_| ()).ok_or(AppError::NotFound)
}

pub async fn module_in_program(pool: &PgPool, p: i64, module_id: i64) -> AppResult<()> {
    let r: Option<(i64,)> =
        sqlx::query_as("select id from modules where id = $1 and program_id = $2")
            .bind(module_id)
            .bind(p)
            .fetch_optional(pool)
            .await?;
    r.map(|_| ()).ok_or(AppError::NotFound)
}

fn check_kind(s: &str) -> &'static str {
    domain::map::CheckKind::from_code(s).code()
}

#[allow(clippy::too_many_arguments)]
pub async fn save_module(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: Option<i64>,
    track_id: i64,
    title: &str,
    summary: &str,
    xp: i32,
    x: i32,
    y: i32,
    check: &str,
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    track_in_program(pool, p, track_id).await?;
    let title = required(title, "err.title_required")?;
    if !(0..=10_000).contains(&xp) || !(0..=40).contains(&x) || !(0..=40).contains(&y) {
        return Err(AppError::Bad("err.bad_number"));
    }
    let id = match module_id {
        Some(id) => {
            module_in_program(pool, p, id).await?;
            sqlx::query(
                "update modules set track_id = $1, title = $2, summary = $3, xp = $4, pos_x = $5, pos_y = $6, check_kind = $7
                  where id = $8",
            )
            .bind(track_id)
            .bind(&title)
            .bind(summary.trim())
            .bind(xp)
            .bind(x)
            .bind(y)
            .bind(check_kind(check))
            .bind(id)
            .execute(pool)
            .await?;
            id
        }
        None => {
            let (id,): (i64,) = sqlx::query_as(
                "insert into modules (program_id, track_id, title, summary, xp, pos_x, pos_y, check_kind)
                 values ($1, $2, $3, $4, $5, $6, $7, $8) returning id",
            )
            .bind(p)
            .bind(track_id)
            .bind(&title)
            .bind(summary.trim())
            .bind(xp)
            .bind(x)
            .bind(y)
            .bind(check_kind(check))
            .fetch_one(pool)
            .await?;
            id
        }
    };
    log_activity(pool, ctx, "module_saved", &title).await;
    Ok(id)
}

pub async fn add_prereq(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    prereq_id: i64,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    module_in_program(pool, p, module_id).await?;
    module_in_program(pool, p, prereq_id).await?;
    let edges: Vec<(i64, i64)> = sqlx::query_as(
        "select mp.module_id, mp.prereq_id from module_prereqs mp join modules m on m.id = mp.module_id where m.program_id = $1",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    if domain::map::would_create_cycle(&edges, module_id, prereq_id) {
        return Err(AppError::Bad("err.cycle"));
    }
    sqlx::query(
        "insert into module_prereqs (module_id, prereq_id) values ($1, $2) on conflict do nothing",
    )
    .bind(module_id)
    .bind(prereq_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_prereq(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    prereq_id: i64,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    module_in_program(pool, p, module_id).await?;
    sqlx::query("delete from module_prereqs where module_id = $1 and prereq_id = $2")
        .bind(module_id)
        .bind(prereq_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Add an item. For quizzes `options` is one option per line and `answer` the
/// 1-based number of the right option.
#[allow(clippy::too_many_arguments)]
pub async fn add_item(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    kind: &str,
    title: &str,
    body: &str,
    url: Option<String>,
    options: &str,
    answer: Option<usize>,
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    module_in_program(pool, p, module_id).await?;
    let kind = match kind {
        "topic" | "material" | "quiz" | "practical" => kind,
        _ => return Err(AppError::Bad("err.bad_kind")),
    };
    let title = required(title, "err.title_required")?;
    let url = match super::opt_text(url) {
        Some(u) => Some(super::valid_url(&u)?),
        None => None,
    };
    let quiz = if kind == "quiz" {
        let opts: Vec<String> = options
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        let a = answer.unwrap_or(0);
        if opts.len() < 2 || a == 0 || a > opts.len() {
            return Err(AppError::Bad("err.bad_quiz"));
        }
        Some(serde_json::json!({ "options": opts, "answer": a - 1 }))
    } else {
        None
    };
    let (id,): (i64,) = sqlx::query_as(
        "insert into module_items (module_id, kind, title, body, url, quiz, position)
         values ($1, $2, $3, $4, $5, $6, (select coalesce(max(position), 0) + 1 from module_items where module_id = $1))
         returning id",
    )
    .bind(module_id)
    .bind(kind)
    .bind(&title)
    .bind(body.trim())
    .bind(&url)
    .bind(quiz)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn remove_item(pool: &PgPool, ctx: &AuthCtx, item_id: i64) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let r = sqlx::query(
        "delete from module_items i using modules m where i.id = $1 and m.id = i.module_id and m.program_id = $2",
    )
    .bind(item_id)
    .bind(p)
    .execute(pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn set_skill_weight(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    skill_id: i64,
    weight: f64,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    module_in_program(pool, p, module_id).await?;
    let s: Option<(i64,)> =
        sqlx::query_as("select id from skills where id = $1 and program_id = $2")
            .bind(skill_id)
            .bind(p)
            .fetch_optional(pool)
            .await?;
    s.ok_or(AppError::NotFound)?;
    if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
        return Err(AppError::Bad("err.bad_number"));
    }
    if weight == 0.0 {
        sqlx::query("delete from module_skill_weights where module_id = $1 and skill_id = $2")
            .bind(module_id)
            .bind(skill_id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            "insert into module_skill_weights (module_id, skill_id, weight) values ($1, $2, $3)
             on conflict (module_id, skill_id) do update set weight = excluded.weight",
        )
        .bind(module_id)
        .bind(skill_id)
        .bind(weight)
        .execute(pool)
        .await?;
    }
    Ok(())
}

// ---- tasks and rubrics ----

pub async fn tasks_admin(pool: &PgPool, ctx: &AuthCtx) -> AppResult<TasksAdmin> {
    let p = coord(ctx)?;
    let rows: Vec<(i64, String, String, Option<String>, Option<String>, Option<i64>, f64, Option<String>, i64, i64)> =
        sqlx::query_as(
            "select t.id, t.title, t.assignee_kind, tm.name, u.full_name, extract(epoch from t.due_at)::bigint, t.weight, r.name,
                    (select count(*) from submissions s where s.task_id = t.id),
                    (select count(*) from reviews rv join submissions s on s.id = rv.submission_id where s.task_id = t.id)
               from tasks t left join teams tm on tm.id = t.team_id left join users u on u.id = t.user_id
               left join rubrics r on r.id = t.rubric_id
              where t.program_id = $1 order by t.due_at nulls last, t.id",
        )
        .bind(p)
        .fetch_all(pool)
        .await?;
    let rubrics: Vec<(i64, String)> =
        sqlx::query_as("select id, name from rubrics where program_id = $1 order by id")
            .bind(p)
            .fetch_all(pool)
            .await?;
    let mut rdto = Vec::new();
    for (id, name) in rubrics {
        rdto.push(RubricDto {
            id,
            name,
            criteria: super::tasks::criteria(pool, Some(id)).await?,
        });
    }
    let teams: Vec<(i64, String)> =
        sqlx::query_as("select id, name from teams where program_id = $1 order by name")
            .bind(p)
            .fetch_all(pool)
            .await?;
    let participants: Vec<(i64, String)> = sqlx::query_as(
        "select u.id, u.full_name from program_members pm join users u on u.id = pm.user_id
          where pm.program_id = $1 and pm.role = 'participant' order by u.full_name",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    Ok(TasksAdmin {
        tasks: rows
            .into_iter()
            .map(
                |(id, title, kind, team, user, due, weight, rubric, subs, reviewed)| AdminTask {
                    id,
                    title,
                    assignee: match kind.as_str() {
                        "team" => team.unwrap_or_default(),
                        "user" => user.unwrap_or_default(),
                        _ => "*".into(),
                    },
                    due: fmt_epoch(due),
                    weight,
                    rubric,
                    submissions: subs,
                    reviewed,
                },
            )
            .collect(),
        rubrics: rdto,
        teams,
        participants,
    })
}

/// Criteria lines: `Title | max | weight` (max and weight optional).
pub fn parse_criteria(text: &str) -> AppResult<Vec<(String, i32, f64)>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
        let title = parts[0].to_string();
        if title.is_empty() {
            return Err(AppError::Bad("err.bad_criteria"));
        }
        let max = match parts.get(1) {
            Some(s) if !s.is_empty() => s
                .parse::<i32>()
                .map_err(|_| AppError::Bad("err.bad_criteria"))?,
            _ => 5,
        };
        let weight = match parts.get(2) {
            Some(s) if !s.is_empty() => s
                .replace(',', ".")
                .parse::<f64>()
                .map_err(|_| AppError::Bad("err.bad_criteria"))?,
            _ => 1.0,
        };
        if !(1..=100).contains(&max) || !(0.0..=100.0).contains(&weight) {
            return Err(AppError::Bad("err.bad_criteria"));
        }
        out.push((title, max, weight));
    }
    if out.is_empty() {
        return Err(AppError::Bad("err.bad_criteria"));
    }
    Ok(out)
}

pub async fn create_rubric(
    pool: &PgPool,
    ctx: &AuthCtx,
    name: &str,
    criteria_text: &str,
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    let name = required(name, "err.name_required")?;
    let crit = parse_criteria(criteria_text)?;
    let mut tx = pool.begin().await?;
    let (id,): (i64,) =
        sqlx::query_as("insert into rubrics (program_id, name) values ($1, $2) returning id")
            .bind(p)
            .bind(&name)
            .fetch_one(&mut *tx)
            .await?;
    for (i, (t, m, w)) in crit.iter().enumerate() {
        sqlx::query("insert into rubric_criteria (rubric_id, title, max_score, weight, position) values ($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(t)
            .bind(m)
            .bind(w)
            .bind(i as i32)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(id)
}

#[allow(clippy::too_many_arguments)]
pub async fn create_task(
    pool: &PgPool,
    ctx: &AuthCtx,
    title: &str,
    description: &str,
    assignee: &str,
    due: &str,
    weight: f64,
    rubric_id: Option<i64>,
    submission_kind: &str,
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    let title = required(title, "err.title_required")?;
    // assignee: "all", "team:<id>", "user:<id>"
    let (kind, team, user) = match assignee.split_once(':') {
        Some(("team", id)) => {
            let id: i64 = id.parse().map_err(|_| AppError::Bad("err.bad_assignee"))?;
            ensure_team(pool, ctx, id).await?;
            ("team", Some(id), None)
        }
        Some(("user", id)) => {
            let id: i64 = id.parse().map_err(|_| AppError::Bad("err.bad_assignee"))?;
            if ensure_member(pool, ctx, id).await? != "participant" {
                return Err(AppError::Bad("err.bad_assignee"));
            }
            ("user", None, Some(id))
        }
        _ if assignee == "all" => ("all", None, None),
        _ => return Err(AppError::Bad("err.bad_assignee")),
    };
    if let Some(r) = rubric_id {
        let ok: Option<(i64,)> =
            sqlx::query_as("select id from rubrics where id = $1 and program_id = $2")
                .bind(r)
                .bind(p)
                .fetch_optional(pool)
                .await?;
        ok.ok_or(AppError::NotFound)?;
    }
    if !weight.is_finite() || !(0.0..=100.0).contains(&weight) {
        return Err(AppError::Bad("err.bad_number"));
    }
    let sk = match submission_kind {
        "link" | "text" | "file" => submission_kind,
        _ => "any",
    };
    let (id,): (i64,) = sqlx::query_as(
        "insert into tasks (program_id, title, description, assignee_kind, team_id, user_id, due_at, weight, rubric_id,
                            submission_kind, created_by)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) returning id",
    )
    .bind(p)
    .bind(&title)
    .bind(description.trim())
    .bind(kind)
    .bind(team)
    .bind(user)
    .bind(parse_local_dt(due))
    .bind(weight)
    .bind(rubric_id)
    .bind(sk)
    .bind(ctx.user_id)
    .fetch_one(pool)
    .await?;
    log_activity(pool, ctx, "task_created", &title).await;
    Ok(id)
}

// ---- people, teams, invites, milestones ----

pub async fn people(pool: &PgPool, ctx: &AuthCtx) -> AppResult<PeopleAdmin> {
    let p = coord(ctx)?;
    let members: Vec<(i64, String, String, String, Option<String>)> = sqlx::query_as(
        "select u.id, u.full_name, u.username, pm.role,
                (select t.name from team_members tm join teams t on t.id = tm.team_id
                  where tm.user_id = u.id and t.program_id = $1 limit 1)
           from program_members pm join users u on u.id = pm.user_id where pm.program_id = $1
          order by pm.role, u.full_name",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let teams: Vec<(i64, String, i64)> = sqlx::query_as(
        "select t.id, t.name, (select count(*) from team_members tm where tm.team_id = t.id) from teams t
          where t.program_id = $1 order by t.name",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let ma: Vec<(i64, String)> = sqlx::query_as(
        "select ma.team_id, u.full_name from mentor_assignments ma join users u on u.id = ma.mentor_id
          where ma.program_id = $1 order by u.full_name",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let invites: Vec<(String, String, Option<String>, i32, i32)> = sqlx::query_as(
        "select i.code, i.role, t.name, i.uses, i.max_uses from invites i left join teams t on t.id = i.team_id
          where i.program_id = $1 order by i.created_at desc",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    Ok(PeopleAdmin {
        mentors: members
            .iter()
            .filter(|m| m.3 == "mentor")
            .map(|m| (m.0, m.1.clone()))
            .collect(),
        participants: members
            .iter()
            .filter(|m| m.3 == "participant")
            .map(|m| (m.0, m.1.clone()))
            .collect(),
        members: members
            .into_iter()
            .map(|(id, name, username, role, team)| PersonRow {
                id,
                name,
                username,
                role,
                team,
            })
            .collect(),
        teams: teams
            .into_iter()
            .map(|(id, name, members)| TeamAdmin {
                mentors: ma
                    .iter()
                    .filter(|m| m.0 == id)
                    .map(|m| m.1.clone())
                    .collect(),
                id,
                name,
                members,
            })
            .collect(),
        invites: invites
            .into_iter()
            .map(|(code, role, team, uses, max_uses)| InviteDto {
                code,
                role,
                team,
                uses,
                max_uses,
            })
            .collect(),
    })
}

pub async fn create_team(pool: &PgPool, ctx: &AuthCtx, name: &str) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    let name = required(name, "err.name_required")?;
    let (id,): (i64,) =
        sqlx::query_as("insert into teams (program_id, name) values ($1, $2) returning id")
            .bind(p)
            .bind(&name)
            .fetch_one(pool)
            .await?;
    log_activity(pool, ctx, "team_created", &name).await;
    Ok(id)
}

/// Put a participant into a team (moves them out of their previous team).
pub async fn set_member_team(
    pool: &PgPool,
    ctx: &AuthCtx,
    user_id: i64,
    team_id: Option<i64>,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    if ensure_member(pool, ctx, user_id).await? != "participant" {
        return Err(AppError::Bad("err.bad_assignee"));
    }
    if let Some(t) = team_id {
        ensure_team(pool, ctx, t).await?;
    }
    let mut tx = pool.begin().await?;
    sqlx::query("delete from team_members where user_id = $1 and team_id in (select id from teams where program_id = $2)")
        .bind(user_id)
        .bind(p)
        .execute(&mut *tx)
        .await?;
    if let Some(t) = team_id {
        sqlx::query("insert into team_members (team_id, user_id) values ($1, $2)")
            .bind(t)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn assign_mentor(
    pool: &PgPool,
    ctx: &AuthCtx,
    mentor_id: i64,
    team_id: i64,
    assign: bool,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    if ensure_member(pool, ctx, mentor_id).await? != "mentor" {
        return Err(AppError::Bad("err.not_mentor"));
    }
    ensure_team(pool, ctx, team_id).await?;
    if assign {
        sqlx::query(
            "insert into mentor_assignments (program_id, mentor_id, team_id) values ($1, $2, $3) on conflict do nothing",
        )
        .bind(p)
        .bind(mentor_id)
        .bind(team_id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query("delete from mentor_assignments where mentor_id = $1 and team_id = $2")
            .bind(mentor_id)
            .bind(team_id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

pub async fn create_invite(
    pool: &PgPool,
    ctx: &AuthCtx,
    role: &str,
    team_id: Option<i64>,
    max_uses: i32,
) -> AppResult<String> {
    let p = coord_w(ctx)?;
    let role = match role {
        "participant" | "mentor" => role,
        _ => return Err(AppError::Bad("err.bad_role")),
    };
    if let Some(t) = team_id {
        ensure_team(pool, ctx, t).await?;
    }
    let max_uses = max_uses.clamp(1, 1000);
    for _ in 0..5 {
        let code = random_code(8);
        let r = sqlx::query(
            "insert into invites (program_id, code, role, team_id, max_uses, created_by) values ($1, $2, $3, $4, $5, $6)",
        )
        .bind(p)
        .bind(&code)
        .bind(role)
        .bind(team_id)
        .bind(max_uses)
        .bind(ctx.user_id)
        .execute(pool)
        .await;
        match r {
            Ok(_) => return Ok(code),
            Err(e) => match AppError::from(e) {
                AppError::Conflict(_) => continue,
                other => return Err(other),
            },
        }
    }
    Err(AppError::Internal("invite code collision".into()))
}

pub async fn create_milestone(
    pool: &PgPool,
    ctx: &AuthCtx,
    title: &str,
    modules: &[i64],
    tasks: &[i64],
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    let title = required(title, "err.title_required")?;
    for m in modules {
        module_in_program(pool, p, *m).await?;
    }
    for t in tasks {
        let ok: Option<(i64,)> =
            sqlx::query_as("select id from tasks where id = $1 and program_id = $2")
                .bind(t)
                .bind(p)
                .fetch_optional(pool)
                .await?;
        ok.ok_or(AppError::NotFound)?;
    }
    let (id,): (i64,) = sqlx::query_as(
        "insert into milestones (program_id, title, position)
         values ($1, $2, (select coalesce(max(position), 0) + 1 from milestones where program_id = $1)) returning id",
    )
    .bind(p)
    .bind(&title)
    .fetch_one(pool)
    .await?;
    for m in modules {
        sqlx::query("insert into milestone_requirements (milestone_id, module_id) values ($1, $2)")
            .bind(id)
            .bind(m)
            .execute(pool)
            .await?;
    }
    for t in tasks {
        sqlx::query("insert into milestone_requirements (milestone_id, task_id) values ($1, $2)")
            .bind(id)
            .bind(t)
            .execute(pool)
            .await?;
    }
    Ok(id)
}

/// Ranking as CSV (individual and team rows). Formula columns are included so
/// the export explains itself.
pub async fn ranking_csv(pool: &PgPool, ctx: &AuthCtx) -> AppResult<String> {
    if !(ctx.is_coordinator() || ctx.is_mentor()) {
        return Err(AppError::Forbidden);
    }
    let r = super::learn::ranking(pool, ctx).await?;
    let mut out = String::from(
        "type,place,name,team,score,xp,xp_share,task_quality,quality_tasks,on_time_hits,on_time_tasks,xp_points,quality_points,on_time_points\n",
    );
    let esc = |s: &str| {
        let s = s.replace('"', "\"\"");
        // neutralise spreadsheet formulas
        if s.starts_with(['=', '+', '-', '@']) {
            format!("\"'{s}\"")
        } else {
            format!("\"{s}\"")
        }
    };
    for (kind, rows) in [("person", &r.people), ("team", &r.teams)] {
        for row in rows {
            let b = &row.b;
            out.push_str(&format!(
                "{kind},{},{},{},{:.2},{},{:.4},{:.4},{},{},{},{:.2},{:.2},{:.2}\n",
                row.place,
                esc(&row.name),
                esc(row.team.as_deref().unwrap_or("")),
                b.score,
                b.xp_earned,
                b.xp_ratio,
                b.quality,
                b.quality_n,
                b.on_time_hits,
                b.on_time_n,
                b.xp_pts,
                b.quality_pts,
                b.on_time_pts
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn criteria_parsing() {
        let c = parse_criteria("Problem | 5 | 2\nHəll|10\nKomanda").unwrap();
        assert_eq!(
            c,
            vec![
                ("Problem".into(), 5, 2.0),
                ("Həll".into(), 10, 1.0),
                ("Komanda".into(), 5, 1.0)
            ]
        );
        assert!(parse_criteria("").is_err());
        assert!(parse_criteria("X | abc").is_err());
        assert!(parse_criteria("X | 0").is_err());
        assert!(parse_criteria(" | 5").is_err());
    }
}
