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
    let mut overdue = 0i64;
    for ((kind, id), n) in f.overdue_by_owner() {
        overdue += n as i64;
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
    // heatmap columns: modules grouped by track, then by column
    let cols: Vec<(i64, String, String)> = sqlx::query_as(
        "select m.id, m.title, t.name from modules m join tracks t on t.id = m.track_id
          where m.program_id = $1 order by t.position, t.id, m.pos_x, m.pos_y, m.id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let heat_rows: Vec<(i64, String, Vec<f64>)> = f
        .teams
        .iter()
        .map(|(id, n)| {
            let lv = f.heat_levels(*id);
            let vals = cols
                .iter()
                .map(|c| {
                    f.modules
                        .iter()
                        .position(|m| m.id == c.0)
                        .map(|i| lv[i] as f64)
                        .unwrap_or(0.0)
                })
                .collect();
            (*id, n.clone(), vals)
        })
        .collect();
    let avg_progress = if f.participants.is_empty() || f.modules.is_empty() {
        0.0
    } else {
        f.participants
            .iter()
            .map(|(u, _)| f.modules_done(*u) as f64 / f.modules.len() as f64)
            .sum::<f64>()
            / f.participants.len() as f64
    };
    let oldest: Option<(Option<chrono::DateTime<chrono::Utc>>,)> = sqlx::query_as(
        "select min(s.submitted_at) from submissions s join tasks t on t.id = s.task_id
          where t.program_id = $1 and not exists (select 1 from reviews r where r.submission_id = s.id)
            and s.version = (select max(s2.version) from submissions s2 where s2.task_id = s.task_id
                              and s2.owner_team_id is not distinct from s.owner_team_id
                              and s2.owner_user_id is not distinct from s.owner_user_id)",
    )
    .bind(p)
    .fetch_optional(pool)
    .await?;
    let oldest_wait_h = oldest
        .and_then(|o| o.0)
        .map(|t| (chrono::Utc::now() - t).num_hours().max(0))
        .unwrap_or(0);
    let mut gates_ready = 0i64;
    for (tid, _) in &f.teams {
        gates_ready += super::learn::team_gates(pool, &f, p, *tid)
            .await?
            .iter()
            .filter(|g| g.state == "ready")
            .count() as i64;
    }
    let (public, slug): (bool, String) = sqlx::query_as(
        "select p.public_leaderboard, o.slug from programs p join orgs o on o.id = p.org_id where p.id = $1",
    )
    .bind(p)
    .fetch_one(pool)
    .await?;
    Ok(Dashboard {
        program_name: ctx.program_name.clone(),
        participants: f.participants.len() as i64,
        teams: f.teams.len() as i64,
        mentors,
        modules: f.modules.len() as i64,
        tasks: f.tasks.len() as i64,
        waiting_reviews: waiting,
        heat_modules: cols.iter().map(|c| (c.0, c.1.clone())).collect(),
        heat_late: heat_rows.iter().map(|_| vec![]).collect(),
        heat_rows,
        heat_cols: cols,
        at_risk,
        recent: recent_activity(pool, p, None, 12).await?,
        avg_progress,
        overdue,
        oldest_wait_h,
        gates_ready,
        public_url: public.then(|| format!("/o/{slug}/p/{p}/reytinq")),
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
    let public: Vec<(i64, bool)> =
        sqlx::query_as("select id, public_leaderboard from programs where org_id = $1")
            .bind(org)
            .fetch_all(pool)
            .await?;
    let (org_slug,): (String,) = sqlx::query_as("select slug from orgs where id = $1")
        .bind(org)
        .fetch_one(pool)
        .await?;
    let d = |x: Option<NaiveDate>| {
        x.map(|d| d.format("%d.%m.%Y").to_string())
            .unwrap_or_default()
    };
    let iso = |x: Option<NaiveDate>| {
        x.map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    };
    Ok(ProgramsData {
        programs: rows
            .into_iter()
            .map(|(id, name, kind, s, e, status, _)| ProgramDto {
                current: Some(id) == ctx.program_id,
                public_leaderboard: public.iter().any(|x| x.0 == id && x.1),
                id,
                name,
                kind,
                starts_on: d(s),
                ends_on: d(e),
                starts_iso: iso(s),
                ends_iso: iso(e),
                status,
            })
            .collect(),
        weights,
        org_slug,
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
    #[allow(clippy::type_complexity)]
    let items: Vec<(i64, i64, String, String, String, Option<String>, Option<serde_json::Value>)> = sqlx::query_as(
        "select i.module_id, i.id, i.kind, i.title, i.body, i.url, i.quiz from module_items i join modules m on m.id = i.module_id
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
    let learners: Vec<(i64, i64)> = sqlx::query_as(
        "select mp.module_id, count(*) from module_progress mp join modules m on m.id = mp.module_id
          where m.program_id = $1 group by mp.module_id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let edges: Vec<(i64, i64)> = pre.iter().map(|r| (r.0, r.1)).collect();
    let en = ctx.lang == "en";
    Ok(MapAdmin {
        edges,
        gates: super::learn::map_gates(pool, p, None).await?,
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
                            body: r.4.clone(),
                            url: r.5.clone(),
                            options: r
                                .6
                                .as_ref()
                                .and_then(|q| q.get("options").cloned())
                                .and_then(|o| serde_json::from_value::<Vec<String>>(o).ok())
                                .unwrap_or_default(),
                            answer: r
                                .6
                                .as_ref()
                                .and_then(|q| q.get("answer"))
                                .and_then(|a| a.as_u64())
                                .map(|a| a as usize),
                        })
                        .collect(),
                    learners: learners
                        .iter()
                        .find(|x| x.0 == id)
                        .map(|x| x.1)
                        .unwrap_or(0),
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
    #[allow(clippy::type_complexity)]
    let rows: Vec<(i64, String, String, Option<String>, Option<String>, Option<i64>, f64, Option<String>, i64, i64, String, Option<i64>, Option<i64>, Option<i64>, String)> =
        sqlx::query_as(
            "select t.id, t.title, t.assignee_kind, tm.name, u.full_name, extract(epoch from t.due_at)::bigint, t.weight, r.name,
                    (select count(*) from submissions s where s.task_id = t.id),
                    (select count(*) from reviews rv join submissions s on s.id = rv.submission_id where s.task_id = t.id),
                    t.description, t.team_id, t.user_id, t.rubric_id, t.submission_kind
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
        let (tasks, reviews): (i64, i64) = sqlx::query_as(
            "select (select count(*) from tasks where rubric_id = $1),
                    (select count(*) from reviews rv join submissions s on s.id = rv.submission_id
                       join tasks t on t.id = s.task_id where t.rubric_id = $1)",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;
        rdto.push(RubricDto {
            id,
            name,
            criteria: super::tasks::criteria(pool, Some(id)).await?,
            tasks,
            frozen: reviews > 0,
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
                |(
                    id,
                    title,
                    kind,
                    team,
                    user,
                    due,
                    weight,
                    rubric,
                    subs,
                    reviewed,
                    description,
                    team_id,
                    user_id,
                    rubric_id,
                    submission_kind,
                )| AdminTask {
                    id,
                    title,
                    assignee: match kind.as_str() {
                        "team" => team.unwrap_or_default(),
                        "user" => user.unwrap_or_default(),
                        _ => crate::i18n::t(crate::i18n::Lang::from_code(&ctx.lang), "assign.all")
                            .to_string(),
                    },
                    assignee_key: match kind.as_str() {
                        "team" => format!("team:{}", team_id.unwrap_or(0)),
                        "user" => format!("user:{}", user_id.unwrap_or(0)),
                        _ => "all".into(),
                    },
                    due_local: due
                        .and_then(|d| chrono::DateTime::<chrono::Utc>::from_timestamp(d, 0))
                        .map(|d| {
                            d.with_timezone(&super::tz())
                                .format("%Y-%m-%dT%H:%M")
                                .to_string()
                        })
                        .unwrap_or_default(),
                    due: fmt_epoch(due),
                    weight,
                    rubric,
                    submissions: subs,
                    reviewed,
                    description,
                    rubric_id,
                    submission_kind,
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
    let users = super::notify::task_users(pool, p, id).await?;
    super::notify::push(
        pool,
        &users,
        Some(p),
        "task_new",
        &title,
        &format!("/tasks/{id}"),
    )
    .await;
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
    let teams: Vec<(i64, String, i64, i64)> = sqlx::query_as(
        "select t.id, t.name, (select count(*) from team_members tm where tm.team_id = t.id),
                (select count(*) from tasks k where k.team_id = t.id)
           from teams t where t.program_id = $1 order by t.name",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let ma: Vec<(i64, i64, String)> = sqlx::query_as(
        "select ma.team_id, u.id, u.full_name from mentor_assignments ma join users u on u.id = ma.mentor_id
          where ma.program_id = $1 order by u.full_name",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let invites: Vec<(i64, String, String, Option<String>, i32, i32)> = sqlx::query_as(
        "select i.id, i.code, i.role, t.name, i.uses, i.max_uses from invites i left join teams t on t.id = i.team_id
          where i.program_id = $1 order by i.created_at desc",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let ms: Vec<(i64, String, i64)> = sqlx::query_as(
        "select m.id, m.title, (select count(*) from milestone_status s where s.milestone_id = m.id)
           from milestones m where m.program_id = $1 order by m.position, m.id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let reqs: Vec<(i64, Option<i64>, Option<i64>)> = sqlx::query_as(
        "select r.milestone_id, r.module_id, r.task_id from milestone_requirements r
           join milestones m on m.id = r.milestone_id where m.program_id = $1 order by r.id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let modules: Vec<(i64, String)> = sqlx::query_as(
        "select m.id, m.title from modules m join tracks t on t.id = m.track_id
          where m.program_id = $1 order by t.position, m.pos_x, m.id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let tasks: Vec<(i64, String)> = sqlx::query_as(
        "select id, title from tasks where program_id = $1 order by due_at nulls last, id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    Ok(PeopleAdmin {
        milestones: ms
            .into_iter()
            .map(|(id, title, passed)| MilestoneAdmin {
                modules: reqs
                    .iter()
                    .filter(|r| r.0 == id)
                    .filter_map(|r| r.1)
                    .collect(),
                tasks: reqs
                    .iter()
                    .filter(|r| r.0 == id)
                    .filter_map(|r| r.2)
                    .collect(),
                id,
                title,
                passed,
            })
            .collect(),
        modules,
        tasks,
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
            .map(|(id, name, members, tasks)| TeamAdmin {
                mentors: ma
                    .iter()
                    .filter(|m| m.0 == id)
                    .map(|m| (m.1, m.2.clone()))
                    .collect(),
                id,
                name,
                members,
                tasks,
            })
            .collect(),
        invites: invites
            .into_iter()
            .map(|(id, code, role, team, uses, max_uses)| InviteDto {
                id,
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

// ---- F2: editing and guarded deletes ----

/// Edit name, type, dates and the public leaderboard switch of a programme.
#[allow(clippy::too_many_arguments)]
pub async fn update_program(
    pool: &PgPool,
    ctx: &AuthCtx,
    program_id: i64,
    name: &str,
    kind: &str,
    starts_on: &str,
    ends_on: &str,
    public_leaderboard: bool,
) -> AppResult<()> {
    ctx.require_coordinator()?;
    let name = required(name, "err.name_required")?;
    let kind = match kind {
        "incubation" | "acceleration" | "hackathon" | "practicum" | "bootcamp" => kind,
        _ => "incubation",
    };
    let pd = |s: &str| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok();
    let (s, e) = (pd(starts_on), pd(ends_on));
    if let (Some(a), Some(b)) = (s, e) {
        if b < a {
            return Err(AppError::Bad("err.bad_dates"));
        }
    }
    let r = sqlx::query(
        "update programs set name = $1, kind = $2, starts_on = $3, ends_on = $4, public_leaderboard = $5
          where id = $6 and org_id = $7",
    )
    .bind(&name)
    .bind(kind)
    .bind(s)
    .bind(e)
    .bind(public_leaderboard)
    .bind(program_id)
    .bind(ctx.org()?)
    .execute(pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    log_activity(pool, ctx, "program_updated", &name).await;
    Ok(())
}

pub async fn rename_track(
    pool: &PgPool,
    ctx: &AuthCtx,
    track_id: i64,
    name: &str,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let name = required(name, "err.name_required")?;
    let r = sqlx::query("update tracks set name = $1 where id = $2 and program_id = $3")
        .bind(&name)
        .bind(track_id)
        .bind(p)
        .execute(pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// Delete a track; only when it has no modules.
pub async fn delete_track(pool: &PgPool, ctx: &AuthCtx, track_id: i64) -> AppResult<()> {
    let p = coord_w(ctx)?;
    track_in_program(pool, p, track_id).await?;
    let (n,): (i64,) = sqlx::query_as("select count(*) from modules where track_id = $1")
        .bind(track_id)
        .fetch_one(pool)
        .await?;
    if n > 0 {
        return Err(AppError::Bad("err.track_not_empty"));
    }
    sqlx::query("delete from tracks where id = $1")
        .bind(track_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Move a track one place up or down.
pub async fn move_track(pool: &PgPool, ctx: &AuthCtx, track_id: i64, up: bool) -> AppResult<()> {
    let p = coord_w(ctx)?;
    track_in_program(pool, p, track_id).await?;
    let list: Vec<(i64,)> =
        sqlx::query_as("select id from tracks where program_id = $1 order by position, id")
            .bind(p)
            .fetch_all(pool)
            .await?;
    let mut ids: Vec<i64> = list.into_iter().map(|x| x.0).collect();
    let i = ids
        .iter()
        .position(|x| *x == track_id)
        .ok_or(AppError::NotFound)?;
    let j = if up {
        i.checked_sub(1)
    } else {
        (i + 1 < ids.len()).then_some(i + 1)
    };
    if let Some(j) = j {
        ids.swap(i, j);
    }
    let mut tx = pool.begin().await?;
    for (pos, id) in ids.iter().enumerate() {
        sqlx::query("update tracks set position = $1 where id = $2")
            .bind(pos as i32)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Delete a module nobody has started yet (items, prerequisites and weights go with it).
pub async fn delete_module(pool: &PgPool, ctx: &AuthCtx, module_id: i64) -> AppResult<()> {
    let p = coord_w(ctx)?;
    module_in_program(pool, p, module_id).await?;
    let (n,): (i64,) = sqlx::query_as("select count(*) from module_progress where module_id = $1")
        .bind(module_id)
        .fetch_one(pool)
        .await?;
    if n > 0 {
        return Err(AppError::Bad("err.module_in_use"));
    }
    let (title,): (String,) = sqlx::query_as("delete from modules where id = $1 returning title")
        .bind(module_id)
        .fetch_one(pool)
        .await?;
    log_activity(pool, ctx, "module_deleted", &title).await;
    Ok(())
}

/// Place a module on the map grid (drag and drop or keyboard moves).
pub async fn move_module(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    track_id: i64,
    x: i32,
    y: i32,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    module_in_program(pool, p, module_id).await?;
    track_in_program(pool, p, track_id).await?;
    if !(0..=40).contains(&x) || !(0..=40).contains(&y) {
        return Err(AppError::Bad("err.bad_number"));
    }
    sqlx::query("update modules set track_id = $1, pos_x = $2, pos_y = $3 where id = $4")
        .bind(track_id)
        .bind(x)
        .bind(y)
        .bind(module_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Item in the caller's programme: returns (module id, kind).
async fn item_in_program(pool: &PgPool, p: i64, item_id: i64) -> AppResult<(i64, String)> {
    sqlx::query_as(
        "select i.module_id, i.kind from module_items i join modules m on m.id = i.module_id
          where i.id = $1 and m.program_id = $2",
    )
    .bind(item_id)
    .bind(p)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)
}

/// Edit a topic, material or practical item.
pub async fn update_item(
    pool: &PgPool,
    ctx: &AuthCtx,
    item_id: i64,
    title: &str,
    body: &str,
    url: Option<String>,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    item_in_program(pool, p, item_id).await?;
    let title = required(title, "err.title_required")?;
    let url = match super::opt_text(url) {
        Some(u) => Some(super::valid_url(&u)?),
        None => None,
    };
    sqlx::query("update module_items set title = $1, body = $2, url = $3 where id = $4")
        .bind(&title)
        .bind(body.trim())
        .bind(&url)
        .bind(item_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Move an item one place up or down inside its module.
pub async fn move_item(pool: &PgPool, ctx: &AuthCtx, item_id: i64, up: bool) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let (module_id, _) = item_in_program(pool, p, item_id).await?;
    let list: Vec<(i64,)> =
        sqlx::query_as("select id from module_items where module_id = $1 order by position, id")
            .bind(module_id)
            .fetch_all(pool)
            .await?;
    let mut ids: Vec<i64> = list.into_iter().map(|x| x.0).collect();
    let i = ids
        .iter()
        .position(|x| *x == item_id)
        .ok_or(AppError::NotFound)?;
    let j = if up {
        i.checked_sub(1)
    } else {
        (i + 1 < ids.len()).then_some(i + 1)
    };
    if let Some(j) = j {
        ids.swap(i, j);
    }
    let mut tx = pool.begin().await?;
    for (pos, id) in ids.iter().enumerate() {
        sqlx::query("update module_items set position = $1 where id = $2")
            .bind(pos as i32 + 1)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Create or edit a quiz question: options in order, `answer` is 0-based.
pub async fn save_quiz_item(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    item_id: Option<i64>,
    question: &str,
    options: Vec<String>,
    answer: usize,
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    module_in_program(pool, p, module_id).await?;
    let question = required(question, "err.title_required")?;
    let opts: Vec<String> = options
        .into_iter()
        .map(|o| o.trim().chars().take(500).collect::<String>())
        .filter(|o| !o.is_empty())
        .collect();
    if opts.len() < 2 || opts.len() > 10 || answer >= opts.len() {
        return Err(AppError::Bad("err.bad_quiz"));
    }
    let quiz = serde_json::json!({ "options": opts, "answer": answer });
    match item_id {
        Some(id) => {
            let (m, kind) = item_in_program(pool, p, id).await?;
            if m != module_id || kind != "quiz" {
                return Err(AppError::NotFound);
            }
            sqlx::query("update module_items set title = $1, quiz = $2 where id = $3")
                .bind(&question)
                .bind(quiz)
                .bind(id)
                .execute(pool)
                .await?;
            Ok(id)
        }
        None => {
            let (id,): (i64,) = sqlx::query_as(
                "insert into module_items (module_id, kind, title, quiz, position)
                 values ($1, 'quiz', $2, $3, (select coalesce(max(position), 0) + 1 from module_items where module_id = $1))
                 returning id",
            )
            .bind(module_id)
            .bind(&question)
            .bind(quiz)
            .fetch_one(pool)
            .await?;
            Ok(id)
        }
    }
}

/// Validate rubric criteria rows from the editor.
pub fn check_criteria(rows: &[CriterionInput]) -> AppResult<Vec<(String, i32, f64)>> {
    let out: Vec<(String, i32, f64)> = rows
        .iter()
        .filter(|c| !c.title.trim().is_empty())
        .map(|c| {
            (
                c.title.trim().chars().take(300).collect(),
                c.max_score,
                c.weight,
            )
        })
        .collect();
    if out.is_empty()
        || out
            .iter()
            .any(|(_, m, w)| !(1..=100).contains(m) || !w.is_finite() || !(0.0..=100.0).contains(w))
    {
        return Err(AppError::Bad("err.bad_criteria"));
    }
    Ok(out)
}

/// Create (id None) or edit a rubric. Criteria of a rubric that already
/// scored reviews stay fixed; only its name can change then.
pub async fn save_rubric(
    pool: &PgPool,
    ctx: &AuthCtx,
    rubric_id: Option<i64>,
    name: &str,
    criteria: Vec<CriterionInput>,
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    let name = required(name, "err.name_required")?;
    let crit = check_criteria(&criteria)?;
    let mut tx = pool.begin().await?;
    let id = match rubric_id {
        Some(id) => {
            let ok: Option<(i64,)> =
                sqlx::query_as("select id from rubrics where id = $1 and program_id = $2")
                    .bind(id)
                    .bind(p)
                    .fetch_optional(&mut *tx)
                    .await?;
            ok.ok_or(AppError::NotFound)?;
            sqlx::query("update rubrics set name = $1 where id = $2")
                .bind(&name)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            let current: Vec<(i64, String, i32, f64)> = sqlx::query_as(
                "select id, title, max_score, weight from rubric_criteria where rubric_id = $1 order by position, id",
            )
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
            let same = current.len() == crit.len()
                && current
                    .iter()
                    .zip(&crit)
                    .all(|(a, b)| a.1 == b.0 && a.2 == b.1 && (a.3 - b.2).abs() < 1e-9);
            if !same {
                let (reviews,): (i64,) = sqlx::query_as(
                    "select count(*) from reviews rv join submissions s on s.id = rv.submission_id
                       join tasks t on t.id = s.task_id where t.rubric_id = $1",
                )
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
                if reviews > 0 {
                    return Err(AppError::Bad("err.rubric_frozen"));
                }
                sqlx::query("delete from rubric_criteria where rubric_id = $1")
                    .bind(id)
                    .execute(&mut *tx)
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
            }
            id
        }
        None => {
            let (id,): (i64,) = sqlx::query_as(
                "insert into rubrics (program_id, name) values ($1, $2) returning id",
            )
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
            id
        }
    };
    tx.commit().await?;
    Ok(id)
}

/// Delete a rubric that no task uses.
pub async fn delete_rubric(pool: &PgPool, ctx: &AuthCtx, rubric_id: i64) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let ok: Option<(i64,)> =
        sqlx::query_as("select id from rubrics where id = $1 and program_id = $2")
            .bind(rubric_id)
            .bind(p)
            .fetch_optional(pool)
            .await?;
    ok.ok_or(AppError::NotFound)?;
    let (n,): (i64,) = sqlx::query_as("select count(*) from tasks where rubric_id = $1")
        .bind(rubric_id)
        .fetch_one(pool)
        .await?;
    if n > 0 {
        return Err(AppError::Bad("err.rubric_in_use"));
    }
    sqlx::query("delete from rubrics where id = $1")
        .bind(rubric_id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn task_in_program(pool: &PgPool, p: i64, task_id: i64) -> AppResult<(String, i64)> {
    sqlx::query_as(
        "select t.title, (select count(*) from submissions s where s.task_id = t.id)
           from tasks t where t.id = $1 and t.program_id = $2",
    )
    .bind(task_id)
    .bind(p)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)
}

/// Edit a task. The assignee can change only while nothing was handed in.
#[allow(clippy::too_many_arguments)]
pub async fn update_task(
    pool: &PgPool,
    ctx: &AuthCtx,
    task_id: i64,
    title: &str,
    description: &str,
    assignee: &str,
    due: &str,
    weight: f64,
    rubric_id: Option<i64>,
    submission_kind: &str,
) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let (_, subs) = task_in_program(pool, p, task_id).await?;
    let title = required(title, "err.title_required")?;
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
    let (cur_kind, cur_team, cur_user): (String, Option<i64>, Option<i64>) =
        sqlx::query_as("select assignee_kind, team_id, user_id from tasks where id = $1")
            .bind(task_id)
            .fetch_one(pool)
            .await?;
    if subs > 0 && (cur_kind != kind || cur_team != team || cur_user != user) {
        return Err(AppError::Bad("err.task_has_work"));
    }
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
    sqlx::query(
        "update tasks set title = $1, description = $2, assignee_kind = $3, team_id = $4, user_id = $5,
                due_at = $6, weight = $7, rubric_id = $8, submission_kind = $9 where id = $10",
    )
    .bind(&title)
    .bind(description.trim())
    .bind(kind)
    .bind(team)
    .bind(user)
    .bind(parse_local_dt(due))
    .bind(weight)
    .bind(rubric_id)
    .bind(sk)
    .bind(task_id)
    .execute(pool)
    .await?;
    log_activity(pool, ctx, "task_updated", &title).await;
    Ok(())
}

/// Delete a task that has no hand-ins yet.
pub async fn delete_task(pool: &PgPool, ctx: &AuthCtx, task_id: i64) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let (title, subs) = task_in_program(pool, p, task_id).await?;
    if subs > 0 {
        return Err(AppError::Bad("err.task_has_work"));
    }
    sqlx::query("delete from tasks where id = $1")
        .bind(task_id)
        .execute(pool)
        .await?;
    log_activity(pool, ctx, "task_deleted", &title).await;
    Ok(())
}

pub async fn rename_team(pool: &PgPool, ctx: &AuthCtx, team_id: i64, name: &str) -> AppResult<()> {
    let p = coord_w(ctx)?;
    ensure_team(pool, ctx, team_id).await?;
    let name = required(name, "err.name_required")?;
    sqlx::query("update teams set name = $1 where id = $2 and program_id = $3")
        .bind(&name)
        .bind(team_id)
        .bind(p)
        .execute(pool)
        .await?;
    Ok(())
}

/// Delete an empty team: no members, no team tasks, no hand-ins.
pub async fn delete_team(pool: &PgPool, ctx: &AuthCtx, team_id: i64) -> AppResult<()> {
    coord_w(ctx)?;
    let name = ensure_team(pool, ctx, team_id).await?;
    let (members, tasks, subs): (i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from team_members where team_id = $1),
                (select count(*) from tasks where team_id = $1),
                (select count(*) from submissions where owner_team_id = $1)",
    )
    .bind(team_id)
    .fetch_one(pool)
    .await?;
    if members + tasks + subs > 0 {
        return Err(AppError::Bad("err.team_not_empty"));
    }
    sqlx::query("delete from teams where id = $1")
        .bind(team_id)
        .execute(pool)
        .await?;
    log_activity(pool, ctx, "team_deleted", &name).await;
    Ok(())
}

/// Revoke an invite (people who joined with it stay).
pub async fn delete_invite(pool: &PgPool, ctx: &AuthCtx, invite_id: i64) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let r = sqlx::query("delete from invites where id = $1 and program_id = $2")
        .bind(invite_id)
        .bind(p)
        .execute(pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

async fn check_requirements(
    pool: &PgPool,
    p: i64,
    modules: &[i64],
    tasks: &[i64],
) -> AppResult<()> {
    for m in modules {
        module_in_program(pool, p, *m).await?;
    }
    for t in tasks {
        task_in_program(pool, p, *t).await?;
    }
    Ok(())
}

/// Create (id None) or edit a milestone gate with its required modules and tasks.
pub async fn save_milestone(
    pool: &PgPool,
    ctx: &AuthCtx,
    milestone_id: Option<i64>,
    title: &str,
    modules: &[i64],
    tasks: &[i64],
) -> AppResult<i64> {
    let p = coord_w(ctx)?;
    let title = required(title, "err.title_required")?;
    check_requirements(pool, p, modules, tasks).await?;
    let mut tx = pool.begin().await?;
    let id = match milestone_id {
        Some(id) => {
            let r =
                sqlx::query("update milestones set title = $1 where id = $2 and program_id = $3")
                    .bind(&title)
                    .bind(id)
                    .bind(p)
                    .execute(&mut *tx)
                    .await?;
            if r.rows_affected() == 0 {
                return Err(AppError::NotFound);
            }
            sqlx::query("delete from milestone_requirements where milestone_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            id
        }
        None => {
            let (id,): (i64,) = sqlx::query_as(
                "insert into milestones (program_id, title, position)
                 values ($1, $2, (select coalesce(max(position), 0) + 1 from milestones where program_id = $1)) returning id",
            )
            .bind(p)
            .bind(&title)
            .fetch_one(&mut *tx)
            .await?;
            id
        }
    };
    for m in modules {
        sqlx::query("insert into milestone_requirements (milestone_id, module_id) values ($1, $2)")
            .bind(id)
            .bind(m)
            .execute(&mut *tx)
            .await?;
    }
    for t in tasks {
        sqlx::query("insert into milestone_requirements (milestone_id, task_id) values ($1, $2)")
            .bind(id)
            .bind(t)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(id)
}

pub async fn delete_milestone(pool: &PgPool, ctx: &AuthCtx, milestone_id: i64) -> AppResult<()> {
    let p = coord_w(ctx)?;
    let r = sqlx::query("delete from milestones where id = $1 and program_id = $2")
        .bind(milestone_id)
        .bind(p)
        .execute(pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// One row per task and owner: what was handed in and how it was scored.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskResultRow {
    pub task: String,
    pub owner_kind: String,
    pub owner: String,
    pub due: String,
    pub status: String,
    pub versions: i32,
    pub first_at: String,
    pub on_time: Option<bool>,
    pub quality: Option<f64>,
    pub weight: f64,
}

/// Task results for exports (coordinators and mentors; mentors see their teams).
pub async fn task_results(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Vec<TaskResultRow>> {
    if !(ctx.is_coordinator() || ctx.is_mentor()) {
        return Err(AppError::Forbidden);
    }
    let p = ctx.program()?;
    let f = Facts::load(pool, p).await?;
    let mine = if ctx.is_mentor() {
        Some(super::mentor_team_ids(pool, p, ctx.user_id).await?)
    } else {
        None
    };
    let mut out = Vec::new();
    for t in &f.tasks {
        let owners: Vec<super::facts::Owner> = match t.kind.as_str() {
            "team" => t
                .team_id
                .into_iter()
                .map(super::facts::Owner::Team)
                .collect(),
            "user" => t
                .user_id
                .into_iter()
                .map(super::facts::Owner::User)
                .collect(),
            _ => {
                let mut v: Vec<super::facts::Owner> = f
                    .teams
                    .iter()
                    .map(|x| super::facts::Owner::Team(x.0))
                    .collect();
                v.extend(
                    f.participants
                        .iter()
                        .filter(|u| !f.team_of.contains_key(&u.0))
                        .map(|u| super::facts::Owner::User(u.0)),
                );
                v
            }
        };
        for o in owners {
            let (kind, name, team) = match o {
                super::facts::Owner::Team(x) => {
                    ("team", f.team_name(x).unwrap_or_default(), Some(x))
                }
                super::facts::Owner::User(u) => (
                    "person",
                    f.participants
                        .iter()
                        .find(|p| p.0 == u)
                        .map(|p| p.1.clone())
                        .unwrap_or_default(),
                    f.team_of.get(&u).copied(),
                ),
            };
            if let Some(m) = &mine {
                if !team.map(|x| m.contains(&x)).unwrap_or(false) {
                    continue;
                }
            }
            let s = f.owner_subs(t.id, o);
            let first = s.and_then(|s| s.first_at);
            out.push(TaskResultRow {
                task: t.title.clone(),
                owner_kind: kind.into(),
                owner: name,
                due: fmt_epoch(t.due_at),
                status: f.status(t.id, o).code().into(),
                versions: s.map(|s| s.latest_version).unwrap_or(0),
                first_at: fmt_epoch(first),
                on_time: first.map(|a| !domain::task::is_late(t.due_at, a)),
                quality: s.and_then(|s| s.quality),
                weight: t.weight,
            });
        }
    }
    Ok(out)
}

/// Neutralise spreadsheet formulas and quote a CSV field.
pub fn csv_field(s: &str) -> String {
    let s = s.replace('"', "\"\"");
    if s.starts_with(['=', '+', '-', '@']) {
        format!("\"'{s}\"")
    } else {
        format!("\"{s}\"")
    }
}

pub async fn tasks_csv(pool: &PgPool, ctx: &AuthCtx) -> AppResult<String> {
    let rows = task_results(pool, ctx).await?;
    let mut out = String::from(
        "task,owner_type,owner,due,status,versions,first_hand_in,on_time,quality,weight\n",
    );
    for r in rows {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            csv_field(&r.task),
            r.owner_kind,
            csv_field(&r.owner),
            csv_field(&r.due),
            r.status,
            r.versions,
            csv_field(&r.first_at),
            r.on_time
                .map(|b| if b { "yes" } else { "no" })
                .unwrap_or(""),
            r.quality.map(|q| format!("{:.4}", q)).unwrap_or_default(),
            r.weight
        ));
    }
    Ok(out)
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
