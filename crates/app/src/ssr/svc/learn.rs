//! Participant side: home, knowledge map, modules, profile, team, ranking.

use super::facts::{Facts, Owner};
use super::{
    ensure_member, fmt_epoch, fmt_ts, log_activity, mentor_team_ids, opt_text, team_of, valid_url,
};
use crate::ssr::{AppError, AppResult, AuthCtx};
use crate::types::*;
use chrono::{DateTime, Utc};
use domain::map::{self, CheckKind, ModuleState, Stored};
use domain::milestone::{gate_progress, gate_state, GateFacts};
use domain::skills;
use domain::task::TaskStatus;
use sqlx::PgPool;
use std::collections::HashMap;

pub fn task_row(f: &Facts, t: &super::facts::TaskFact, o: Owner) -> TaskRow {
    let st = f.status(t.id, o);
    TaskRow {
        id: t.id,
        title: t.title.clone(),
        due: fmt_epoch(t.due_at),
        due_ts: t.due_at,
        status: st.code().to_string(),
        overdue: domain::task::is_overdue(t.due_at, f.now, st),
        owner_kind: match o {
            Owner::Team(_) => "team".into(),
            Owner::User(_) => "user".into(),
        },
        weight: t.weight,
        quality: f.owner_subs(t.id, o).and_then(|s| s.quality),
    }
}

pub fn states_for(f: &Facts, user: Option<i64>) -> HashMap<i64, ModuleState> {
    let ids: Vec<i64> = f.modules.iter().map(|m| m.id).collect();
    match user {
        Some(u) => map::module_states(&ids, &f.prereqs, &f.module_progress_of(u)),
        None => ids.into_iter().map(|i| (i, ModuleState::Open)).collect(),
    }
}

pub async fn recent_activity(
    pool: &PgPool,
    program_id: i64,
    team: Option<i64>,
    limit: i64,
) -> AppResult<Vec<ActivityRow>> {
    let rows: Vec<(DateTime<Utc>, Option<String>, String, String)> = sqlx::query_as(
        "select a.created_at, u.full_name, a.kind, a.subject from activity_log a left join users u on u.id = a.user_id
          where a.program_id = $1 and a.kind <> 'login'
            and ($2::bigint is null or a.user_id in (select user_id from team_members where team_id = $2))
          order by a.created_at desc, a.id desc limit $3",
    )
    .bind(program_id)
    .bind(team)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(t, who, kind, subject)| ActivityRow {
            when: fmt_ts(t),
            who: who.unwrap_or_default(),
            kind,
            subject,
        })
        .collect())
}

pub async fn home(pool: &PgPool, ctx: &AuthCtx) -> AppResult<HomeData> {
    let p = ctx.program()?;
    let f = Facts::load(pool, p).await?;
    let me = ctx.user_id;
    let team = team_of(pool, p, me).await?;
    let mut open: Vec<TaskRow> = f
        .tasks_for_user(me)
        .into_iter()
        .map(|(t, o)| task_row(&f, t, o))
        .filter(|r| {
            TaskStatus::from_code(&r.status)
                .map(|s| s.can_submit())
                .unwrap_or(false)
        })
        .collect();
    open.sort_by_key(|r| r.due_ts.unwrap_or(i64::MAX));
    open.truncate(5);
    let states = states_for(&f, Some(me));
    let pick = |want: ModuleState| f.modules.iter().find(|m| states.get(&m.id) == Some(&want));
    let current = pick(ModuleState::InProgress)
        .or_else(|| pick(ModuleState::Pending))
        .or_else(|| pick(ModuleState::Open));
    let track_names: HashMap<i64, String> =
        sqlx::query_as::<_, (i64, String)>("select id, name from tracks where program_id = $1")
            .bind(p)
            .fetch_all(pool)
            .await?
            .into_iter()
            .collect();
    let people = f.rank_people();
    let mine = people.iter().find(|r| r.key == me);
    Ok(HomeData {
        program_name: ctx.program_name.clone(),
        team: team.clone(),
        due_soon: open,
        current_module: current.map(|m| ModuleCard {
            id: m.id,
            title: m.title.clone(),
            track: track_names.get(&m.track_id).cloned().unwrap_or_default(),
            state: states[&m.id].code().into(),
            xp: m.xp,
        }),
        xp: f.xp_of(me),
        xp_total: f.xp_total(),
        place: mine.map(|r| r.place),
        people: people.len(),
        score: mine.map(|r| r.breakdown.score).unwrap_or(0.0),
        modules_done: f.modules_done(me),
        modules_total: f.modules.len(),
        recent: recent_activity(pool, p, team.map(|t| t.0), 6).await?,
    })
}

pub async fn tracks(pool: &PgPool, program_id: i64) -> AppResult<Vec<TrackDto>> {
    let rows: Vec<(i64, String, String, i32)> = sqlx::query_as(
        "select id, name, color, position from tracks where program_id = $1 order by position, id",
    )
    .bind(program_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, color, position)| TrackDto {
            id,
            name,
            color,
            position,
        })
        .collect())
}

pub async fn map_data(pool: &PgPool, ctx: &AuthCtx) -> AppResult<MapData> {
    let p = ctx.program()?;
    let f = Facts::load(pool, p).await?;
    let personal = ctx.is_participant();
    let states = states_for(&f, personal.then_some(ctx.user_id));
    let rows: Vec<(i64, i64, String, i32, i32, i32, String)> = sqlx::query_as(
        "select id, track_id, title, pos_x, pos_y, xp, check_kind from modules where program_id = $1 order by id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    Ok(MapData {
        tracks: tracks(pool, p).await?,
        modules: rows
            .into_iter()
            .map(|(id, track_id, title, x, y, xp, check_kind)| MapModule {
                id,
                track_id,
                title,
                x,
                y,
                xp,
                state: states.get(&id).map(|s| s.code()).unwrap_or("open").into(),
                check_kind,
            })
            .collect(),
        edges: f.prereqs.clone(),
        personal,
        xp: if personal { f.xp_of(ctx.user_id) } else { 0 },
        xp_total: f.xp_total(),
    })
}

#[derive(sqlx::FromRow)]
struct ModRow {
    id: i64,
    title: String,
    summary: String,
    track: String,
    xp: i32,
    check_kind: String,
}

async fn module_in_program(pool: &PgPool, ctx: &AuthCtx, module_id: i64) -> AppResult<ModRow> {
    sqlx::query_as(
        "select m.id, m.title, m.summary, t.name as track, m.xp, m.check_kind from modules m
           join tracks t on t.id = m.track_id where m.id = $1 and m.program_id = $2",
    )
    .bind(module_id)
    .bind(ctx.program()?)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn module_page(pool: &PgPool, ctx: &AuthCtx, module_id: i64) -> AppResult<ModulePage> {
    let m = module_in_program(pool, ctx, module_id).await?;
    let p = ctx.program()?;
    let f = Facts::load(pool, p).await?;
    let personal = ctx.is_participant();
    let states = states_for(&f, personal.then_some(ctx.user_id));
    let state = states.get(&m.id).copied().unwrap_or(ModuleState::Open);
    let items: Vec<(i64, String, String, String, Option<String>, Option<serde_json::Value>, bool)> = sqlx::query_as(
        "select i.id, i.kind, i.title, i.body, i.url, i.quiz,
                exists(select 1 from module_item_marks mk where mk.item_id = i.id and mk.user_id = $2)
           from module_items i where i.module_id = $1 order by i.position, i.id",
    )
    .bind(m.id)
    .bind(ctx.user_id)
    .fetch_all(pool)
    .await?;
    let progress: Option<(Option<f64>, Option<String>, Option<String>)> = sqlx::query_as(
        "select quiz_score, practical_text, practical_url from module_progress where user_id = $1 and module_id = $2",
    )
    .bind(ctx.user_id)
    .bind(m.id)
    .fetch_optional(pool)
    .await?;
    let skills: Vec<(String, String, f64)> = sqlx::query_as(
        "select s.name_az, s.name_en, w.weight from module_skill_weights w join skills s on s.id = w.skill_id
          where w.module_id = $1 order by w.weight desc, s.position",
    )
    .bind(m.id)
    .fetch_all(pool)
    .await?;
    let titles: HashMap<i64, String> = f.modules.iter().map(|x| (x.id, x.title.clone())).collect();
    let prog = f.module_progress_of(ctx.user_id);
    let (quiz_score, practical_text, practical_url) = progress.unwrap_or((None, None, None));
    Ok(ModulePage {
        id: m.id,
        title: m.title,
        summary: m.summary,
        track: m.track,
        xp: m.xp,
        check_kind: m.check_kind,
        state: state.code().into(),
        items: items
            .into_iter()
            .map(|(id, kind, title, body, url, quiz, marked)| ItemDto {
                id,
                kind,
                title,
                body,
                url,
                marked,
                options: quiz
                    .and_then(|q| q.get("options").cloned())
                    .and_then(|o| serde_json::from_value::<Vec<String>>(o).ok())
                    .unwrap_or_default(),
            })
            .collect(),
        prereqs: f
            .prereqs
            .iter()
            .filter(|(mm, _)| *mm == m.id)
            .map(|(_, pr)| {
                (
                    *pr,
                    titles.get(pr).cloned().unwrap_or_default(),
                    prog.get(pr) == Some(&Stored::Done),
                )
            })
            .collect(),
        quiz_score,
        practical_text,
        practical_url,
        can_act: personal
            && !ctx.program_archived
            && matches!(state, ModuleState::Open | ModuleState::InProgress),
        skills: skills
            .into_iter()
            .map(|(az, en, w)| (if ctx.lang == "en" { en } else { az }, w))
            .collect(),
    })
}

/// Participant may act on a module: in programme, unlocked, not finished.
async fn actionable(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
) -> AppResult<(ModRow, ModuleState)> {
    if !ctx.is_participant() {
        return Err(AppError::Forbidden);
    }
    ctx.program_w()?;
    let m = module_in_program(pool, ctx, module_id).await?;
    let f = Facts::load(pool, ctx.program()?).await?;
    let st = states_for(&f, Some(ctx.user_id))
        .get(&m.id)
        .copied()
        .unwrap_or(ModuleState::Locked);
    match st {
        ModuleState::Locked => Err(AppError::Bad("err.module_locked")),
        ModuleState::Done | ModuleState::Pending => Err(AppError::Bad("err.module_finished")),
        s => Ok((m, s)),
    }
}

async fn touch_progress(pool: &PgPool, user: i64, module: i64) -> AppResult<()> {
    sqlx::query(
        "insert into module_progress (user_id, module_id, status) values ($1, $2, 'in_progress') on conflict do nothing",
    )
    .bind(user)
    .bind(module)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_item(pool: &PgPool, ctx: &AuthCtx, item_id: i64, marked: bool) -> AppResult<()> {
    let (module_id,): (i64,) = sqlx::query_as(
        "select i.module_id from module_items i join modules m on m.id = i.module_id where i.id = $1 and m.program_id = $2",
    )
    .bind(item_id)
    .bind(ctx.program()?)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::NotFound)?;
    actionable(pool, ctx, module_id).await?;
    if marked {
        sqlx::query("insert into module_item_marks (user_id, item_id) values ($1, $2) on conflict do nothing")
            .bind(ctx.user_id)
            .bind(item_id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query("delete from module_item_marks where user_id = $1 and item_id = $2")
            .bind(ctx.user_id)
            .bind(item_id)
            .execute(pool)
            .await?;
    }
    touch_progress(pool, ctx.user_id, module_id).await?;
    Ok(())
}

async fn all_items_marked(pool: &PgPool, user: i64, module_id: i64) -> AppResult<bool> {
    let (missing,): (i64,) = sqlx::query_as(
        "select count(*) from module_items i where i.module_id = $1 and i.kind in ('topic', 'material')
            and not exists (select 1 from module_item_marks mk where mk.item_id = i.id and mk.user_id = $2)",
    )
    .bind(module_id)
    .bind(user)
    .fetch_one(pool)
    .await?;
    Ok(missing == 0)
}

async fn set_done(pool: &PgPool, ctx: &AuthCtx, m: &ModRow, quiz: Option<f64>) -> AppResult<()> {
    sqlx::query(
        "insert into module_progress (user_id, module_id, status, completed_at, quiz_score) values ($1, $2, 'done', now(), $3)
         on conflict (user_id, module_id) do update set status = 'done', completed_at = now(),
            quiz_score = coalesce(excluded.quiz_score, module_progress.quiz_score)",
    )
    .bind(ctx.user_id)
    .bind(m.id)
    .bind(quiz)
    .execute(pool)
    .await?;
    log_activity(pool, ctx, "module_done", &m.title).await;
    Ok(())
}

/// Finish a module without a check (all topics/materials marked).
pub async fn complete_module(pool: &PgPool, ctx: &AuthCtx, module_id: i64) -> AppResult<()> {
    let (m, _) = actionable(pool, ctx, module_id).await?;
    let marked = all_items_marked(pool, ctx.user_id, m.id).await?;
    match map::completion_after_check(CheckKind::from_code(&m.check_kind), marked, None, false) {
        Some(Stored::Done) => set_done(pool, ctx, &m, None).await,
        _ if CheckKind::from_code(&m.check_kind) == CheckKind::None => {
            Err(AppError::Bad("err.items_left"))
        }
        _ => Err(AppError::Bad("err.check_required")),
    }
}

/// Grade a quiz server-side; returns the share of correct answers.
pub async fn submit_quiz(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    answers: Vec<Option<usize>>,
) -> AppResult<f64> {
    let (m, _) = actionable(pool, ctx, module_id).await?;
    if CheckKind::from_code(&m.check_kind) != CheckKind::Quiz {
        return Err(AppError::Bad("err.check_required"));
    }
    let qs: Vec<(Option<serde_json::Value>,)> = sqlx::query_as(
        "select quiz from module_items where module_id = $1 and kind = 'quiz' order by position, id",
    )
    .bind(m.id)
    .fetch_all(pool)
    .await?;
    let keys: Vec<usize> = qs
        .into_iter()
        .map(|(q,)| {
            q.and_then(|q| q.get("answer").and_then(|a| a.as_u64()))
                .unwrap_or(0) as usize
        })
        .collect();
    let score = map::grade_quiz(&keys, &answers);
    touch_progress(pool, ctx.user_id, m.id).await?;
    match map::completion_after_check(CheckKind::Quiz, true, Some(score), false) {
        Some(Stored::Done) => set_done(pool, ctx, &m, Some(score)).await?,
        _ => {
            sqlx::query(
                "update module_progress set quiz_score = $1 where user_id = $2 and module_id = $3",
            )
            .bind(score)
            .bind(ctx.user_id)
            .bind(m.id)
            .execute(pool)
            .await?;
            log_activity(pool, ctx, "quiz_failed", &m.title).await;
        }
    }
    Ok(score)
}

pub async fn submit_practical(
    pool: &PgPool,
    ctx: &AuthCtx,
    module_id: i64,
    text: String,
    url: Option<String>,
) -> AppResult<()> {
    let (m, _) = actionable(pool, ctx, module_id).await?;
    if CheckKind::from_code(&m.check_kind) != CheckKind::Practical {
        return Err(AppError::Bad("err.check_required"));
    }
    let text = super::required(&text, "err.text_required")?;
    let url = match opt_text(url) {
        Some(u) => Some(valid_url(&u)?),
        None => None,
    };
    sqlx::query(
        "insert into module_progress (user_id, module_id, status, practical_text, practical_url) values ($1, $2, 'pending', $3, $4)
         on conflict (user_id, module_id) do update set status = 'pending', practical_text = $3, practical_url = $4",
    )
    .bind(ctx.user_id)
    .bind(m.id)
    .bind(&text)
    .bind(&url)
    .execute(pool)
    .await?;
    log_activity(pool, ctx, "practical_sent", &m.title).await;
    Ok(())
}

pub async fn ranking(pool: &PgPool, ctx: &AuthCtx) -> AppResult<RankingData> {
    let p = ctx.program()?;
    let f = Facts::load(pool, p).await?;
    let people = f
        .rank_people()
        .into_iter()
        .map(|r| RankRow {
            place: r.place,
            id: r.key,
            team: f.user_team_name(r.key),
            name: r.name,
            b: r.breakdown,
        })
        .collect();
    let teams = f
        .rank_teams()
        .into_iter()
        .map(|r| RankRow {
            place: r.place,
            id: r.key,
            team: None,
            name: r.name,
            b: r.breakdown,
        })
        .collect();
    Ok(RankingData {
        weights: f.weights.normalized(),
        people,
        teams,
        me: Some(ctx.user_id),
        my_team: f.team_of.get(&ctx.user_id).copied(),
    })
}

/// Skill profile (0..=100 per skill) of a user in the programme.
pub async fn skill_profile(
    pool: &PgPool,
    f: &Facts,
    program_id: i64,
    user: i64,
    lang: &str,
) -> AppResult<Vec<SkillScore>> {
    let skills_rows: Vec<(i64, String, String)> = sqlx::query_as(
        "select id, name_az, name_en from skills where program_id = $1 order by position, id",
    )
    .bind(program_id)
    .fetch_all(pool)
    .await?;
    let mw: Vec<(i64, i64, f64)> = sqlx::query_as(
        "select w.module_id, w.skill_id, w.weight from module_skill_weights w join modules m on m.id = w.module_id
          where m.program_id = $1",
    )
    .bind(program_id)
    .fetch_all(pool)
    .await?;
    let tw: Vec<(i64, i64, f64)> = sqlx::query_as(
        "select w.task_id, w.skill_id, w.weight from task_skill_weights w join tasks t on t.id = w.task_id
          where t.program_id = $1",
    )
    .bind(program_id)
    .fetch_all(pool)
    .await?;
    let prog = f.module_progress_of(user);
    let mut contribs = Vec::new();
    for m in &f.modules {
        let ws: Vec<(i64, f64)> = mw
            .iter()
            .filter(|x| x.0 == m.id)
            .map(|x| (x.1, x.2))
            .collect();
        contribs.extend(skills::module_contrib(
            m.xp as i64,
            &ws,
            prog.get(&m.id) == Some(&Stored::Done),
        ));
    }
    for (t, o) in f.tasks_for_user(user) {
        let ws: Vec<(i64, f64)> = tw
            .iter()
            .filter(|x| x.0 == t.id)
            .map(|x| (x.1, x.2))
            .collect();
        let q = f.owner_subs(t.id, o).and_then(|s| s.quality);
        contribs.extend(skills::task_contrib(t.weight, &ws, q));
    }
    let ids: Vec<i64> = skills_rows.iter().map(|s| s.0).collect();
    let prof = skills::profile(&ids, &contribs);
    Ok(skills_rows
        .into_iter()
        .map(|(id, az, en)| SkillScore {
            name: if lang == "en" { en } else { az },
            value: prof[&id],
        })
        .collect())
}

pub async fn profile(pool: &PgPool, ctx: &AuthCtx, user_id: Option<i64>) -> AppResult<ProfileData> {
    let target = user_id.unwrap_or(ctx.user_id);
    let p = ctx.program()?;
    let role = if target == ctx.user_id && !ctx.is_participant() {
        ctx.role.clone()
    } else {
        ensure_member(pool, ctx, target).await?
    };
    if ctx.is_mentor() && target != ctx.user_id {
        // mentors only see participants of their teams
        let teams = mentor_team_ids(pool, p, ctx.user_id).await?;
        let t = team_of(pool, p, target).await?;
        if !t.map(|t| teams.contains(&t.0)).unwrap_or(false) {
            return Err(AppError::NotFound);
        }
    }
    let (full_name, username): (String, String) =
        sqlx::query_as("select full_name, username from users where id = $1")
            .bind(target)
            .fetch_one(pool)
            .await?;
    let f = Facts::load(pool, p).await?;
    let team = team_of(pool, p, target).await?;
    let done: Vec<(i64, String, String, Option<DateTime<Utc>>, i32)> = sqlx::query_as(
        "select m.id, m.title, t.name, mp.completed_at, m.xp from module_progress mp join modules m on m.id = mp.module_id
           join tracks t on t.id = m.track_id
          where mp.user_id = $1 and m.program_id = $2 and mp.status = 'done' order by mp.completed_at desc nulls last",
    )
    .bind(target)
    .bind(p)
    .fetch_all(pool)
    .await?;
    let people = f.rank_people();
    let mine = people.iter().find(|r| r.key == target);
    let mut badges: Vec<String> = Vec::new();
    if let Some((tid, _)) = &team {
        let ms: Vec<(String,)> = sqlx::query_as(
            "select m.title from milestone_status s join milestones m on m.id = s.milestone_id
              where s.team_id = $1 order by m.position",
        )
        .bind(tid)
        .fetch_all(pool)
        .await?;
        badges.extend(ms.into_iter().map(|x| x.0));
    }
    if !done.is_empty() {
        badges.push("badge.first_module".into());
    }
    if done.len() >= 5 {
        badges.push("badge.five_modules".into());
    }
    if let Some(r) = mine {
        if r.breakdown.on_time_n >= 3 && r.breakdown.on_time_hits == r.breakdown.on_time_n {
            badges.push("badge.punctual".into());
        }
        if r.place == 1 && r.breakdown.score > 0.0 {
            badges.push("badge.leader".into());
        }
    }
    let lang = ctx.lang.clone();
    Ok(ProfileData {
        user_id: target,
        full_name,
        username,
        role,
        org_name: ctx.org_name.clone(),
        program_name: ctx.program_name.clone(),
        team,
        skills: skill_profile(pool, &f, p, target, &lang).await?,
        modules_done: done
            .into_iter()
            .map(|(id, title, track, at, xp)| DoneModule {
                id,
                title,
                track,
                at: at.map(fmt_ts).unwrap_or_default(),
                xp,
            })
            .collect(),
        badges,
        tasks: f
            .tasks_for_user(target)
            .into_iter()
            .map(|(t, o)| task_row(&f, t, o))
            .collect(),
        place: mine.map(|r| r.place),
        people: people.len(),
        b: mine.map(|r| r.breakdown.clone()),
        is_me: target == ctx.user_id,
    })
}

pub async fn team_page(pool: &PgPool, ctx: &AuthCtx, team_id: Option<i64>) -> AppResult<TeamPage> {
    let p = ctx.program()?;
    let team_id = match team_id {
        Some(t) => t,
        None => team_of(pool, p, ctx.user_id)
            .await?
            .map(|t| t.0)
            .ok_or(AppError::NotFound)?,
    };
    let name = super::ensure_team(pool, ctx, team_id).await?;
    if ctx.is_mentor()
        && !mentor_team_ids(pool, p, ctx.user_id)
            .await?
            .contains(&team_id)
    {
        return Err(AppError::NotFound);
    }
    let f = Facts::load(pool, p).await?;
    let member_ids: Vec<i64> = f.members_of(team_id);
    let mut members: Vec<MemberRow> = f
        .participants
        .iter()
        .filter(|(u, _)| member_ids.contains(u))
        .map(|(u, n)| MemberRow {
            id: *u,
            name: n.clone(),
            xp: f.xp_of(*u),
            modules_done: f.modules_done(*u),
        })
        .collect();
    members.sort_by(|a, b| b.xp.cmp(&a.xp).then(a.name.cmp(&b.name)));
    let mentors: Vec<(String,)> = sqlx::query_as(
        "select u.full_name from mentor_assignments ma join users u on u.id = ma.mentor_id
          where ma.team_id = $1 order by u.full_name",
    )
    .bind(team_id)
    .fetch_all(pool)
    .await?;
    let heat = f.heat(team_id);
    let progress = if heat.is_empty() {
        0.0
    } else {
        heat.iter().sum::<f64>() / heat.len() as f64
    };
    // milestone gates
    let ms: Vec<(i64, String, bool)> = sqlx::query_as(
        "select m.id, m.title, exists(select 1 from milestone_status s where s.milestone_id = m.id and s.team_id = $2)
           from milestones m where m.program_id = $1 order by m.position, m.id",
    )
    .bind(p)
    .bind(team_id)
    .fetch_all(pool)
    .await?;
    let reqs: Vec<(i64, Option<i64>, Option<i64>)> = sqlx::query_as(
        "select r.milestone_id, r.module_id, r.task_id from milestone_requirements r
           join milestones m on m.id = r.milestone_id where m.program_id = $1 order by r.id",
    )
    .bind(p)
    .fetch_all(pool)
    .await?;
    let mut gates = Vec::new();
    for (mid, title, approved) in ms {
        let mut gf = GateFacts {
            team_size: member_ids.len(),
            approved,
            ..Default::default()
        };
        let mut list = Vec::new();
        for (_, module, task) in reqs.iter().filter(|r| r.0 == mid) {
            if let Some(m) = module {
                let cnt = member_ids
                    .iter()
                    .filter(|u| matches!(f.progress.get(&(**u, *m)), Some((Stored::Done, _))))
                    .count();
                gf.module_done_counts.push(cnt);
                let need = member_ids.len().div_ceil(2).max(1);
                let t = f
                    .modules
                    .iter()
                    .find(|x| x.id == *m)
                    .map(|x| x.title.clone())
                    .unwrap_or_default();
                list.push((t, cnt >= need));
            }
            if let Some(t) = task {
                let ok = f.status(*t, Owner::Team(team_id)) == TaskStatus::Accepted;
                gf.tasks_accepted.push(ok);
                let title = f
                    .tasks
                    .iter()
                    .find(|x| x.id == *t)
                    .map(|x| x.title.clone())
                    .unwrap_or_default();
                list.push((title, ok));
            }
        }
        gates.push(GateDto {
            id: mid,
            title,
            state: gate_state(&gf).code().into(),
            progress: gate_progress(&gf),
            requirements: list,
        });
    }
    let teams_rank = f.rank_teams();
    let mine = teams_rank.iter().find(|r| r.key == team_id);
    Ok(TeamPage {
        id: team_id,
        name,
        members,
        mentors: mentors.into_iter().map(|m| m.0).collect(),
        progress,
        gates,
        tasks: f
            .tasks_for_team(team_id)
            .into_iter()
            .map(|(t, o)| task_row(&f, t, o))
            .collect(),
        can_approve: ctx.is_coordinator() && !ctx.program_archived,
        place: mine.map(|r| r.place),
        score: mine.map(|r| r.breakdown.score),
    })
}

pub async fn approve_gate(
    pool: &PgPool,
    ctx: &AuthCtx,
    milestone_id: i64,
    team_id: i64,
) -> AppResult<()> {
    ctx.require_coordinator()?;
    let p = ctx.program_w()?;
    super::ensure_team(pool, ctx, team_id).await?;
    let (title,): (String,) =
        sqlx::query_as("select title from milestones where id = $1 and program_id = $2")
            .bind(milestone_id)
            .bind(p)
            .fetch_optional(pool)
            .await?
            .ok_or(AppError::NotFound)?;
    let page = team_page(pool, ctx, Some(team_id)).await?;
    let gate = page
        .gates
        .iter()
        .find(|g| g.id == milestone_id)
        .ok_or(AppError::NotFound)?;
    if gate.state == "blocked" {
        return Err(AppError::Bad("err.gate_blocked"));
    }
    sqlx::query(
        "insert into milestone_status (milestone_id, team_id, approved_by) values ($1, $2, $3) on conflict do nothing",
    )
    .bind(milestone_id)
    .bind(team_id)
    .bind(ctx.user_id)
    .execute(pool)
    .await?;
    log_activity(
        pool,
        ctx,
        "gate_approved",
        &format!("{}: {}", page.name, title),
    )
    .await;
    Ok(())
}
