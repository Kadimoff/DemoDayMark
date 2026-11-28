//! Coordinator API: setup (settings, rubric, teams, jurors), live stage and
//! timer control, results, reveal, history. Every handler acts on the
//! DemoDay of the coordinator's current programme; ids from the request are
//! only resolved inside that event (anything else is 404).

use super::hub::{Aud, Hub};
use super::repo::{self, now_ms, EventRow};
use super::{base_url, ok, qr, ApiErr, ApiResult, Coord, CoordCtx};
use app::ssr::auth::{random_token, token_hash};
use app::ssr::AppState;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::{Extension, Json};
use domain::demoday::api::*;
use domain::demoday::reveal;
use domain::demoday::timer::{self, TimerAction};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

pub async fn reload(pool: &PgPool, id: i64) -> ApiResult<EventRow> {
    repo::event_by_id(pool, id)
        .await?
        .ok_or_else(ApiErr::not_found)
}

pub async fn push_stage(pool: &PgPool, hub: &Hub, event: i64) -> ApiResult<()> {
    let ev = reload(pool, event).await?;
    let stage = repo::stage(pool, &ev).await?;
    hub.send(event, Aud::All, &WsMsg::Stage { stage });
    Ok(())
}

pub async fn push_reveal(pool: &PgPool, hub: &Hub, event: i64) -> ApiResult<()> {
    let ev = reload(pool, event).await?;
    hub.send(
        event,
        Aud::All,
        &WsMsg::Reveal {
            reveal: repo::reveal_public(&ev),
        },
    );
    Ok(())
}

fn done() -> Response {
    ok(json!({"ok": true}))
}

#[derive(Deserialize, Default)]
pub struct EnableIn {
    #[serde(default)]
    pub name: Option<String>,
}

pub async fn enable(
    State(st): State<AppState>,
    CoordCtx(ctx): CoordCtx,
    body: Option<Json<EnableIn>>,
) -> ApiResult<Response> {
    let program = ctx
        .program_id
        .ok_or_else(|| ApiErr::bad("err.no_program"))?;
    if ctx.program_archived {
        return Err(ApiErr::archived());
    }
    let name = body
        .and_then(|b| b.0.name)
        .map(|s| s.trim().chars().take(120).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{} DemoDay", ctx.program_name));
    let id = repo::ensure_event(&st.pool, ctx.org_id.unwrap_or(0), program, &name).await?;
    Ok(ok(json!({"event_id": id})))
}

pub fn soffice() -> Option<String> {
    if let Ok(p) = std::env::var("SOFFICE") {
        if !p.trim().is_empty() && std::path::Path::new(p.trim()).exists() {
            return Some(p.trim().to_string());
        }
    }
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        for name in ["soffice", "libreoffice"] {
            let p = std::path::Path::new(dir).join(name);
            if p.exists() {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }
    None
}

pub async fn state(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    headers: HeaderMap,
    c: Coord,
) -> ApiResult<Response> {
    let pool = &st.pool;
    let ev = &c.ev;
    let base = base_url(&headers);
    let teams = repo::teams(pool, ev.id).await?;
    let crit = repo::criteria(pool, ev.id).await?;
    let jur = repo::jurors(pool, ev.id).await?;
    let sc = repo::scores(pool, ev.id, None).await?;
    let results = repo::compute(ev, &teams, &jur, &crit, &sc);
    let mut ateams = Vec::new();
    for t in &teams {
        let pres = repo::active_presentation(pool, t.id)
            .await?
            .map(|f| f.info(format!("/dd/api/admin/file/{}", f.id)));
        ateams.push(AdminTeam {
            id: t.id,
            name: t.name.clone(),
            project: t.project.clone(),
            order_index: t.order_index as i64,
            active: t.active,
            entry_score: t.entry_score,
            code: t.code.as_deref().map(repo::pretty_code),
            link: t
                .code
                .as_deref()
                .map(|c| format!("{base}/t/{}", repo::pretty_code(c))),
            presentation: pres,
            site_url: t.site_url.clone(),
            members: repo::str_list(&t.members),
            linked_team: t.team_id,
        });
    }
    let online = hub.online(ev.id);
    let invites: Vec<(i64, i64)> = sqlx::query_as(
        "select juror_id, max(expires_at) from dd_invites where event_id = $1 and used_at is null
            and revoked_at is null and expires_at > $2 group by juror_id",
    )
    .bind(ev.id)
    .bind(now_ms())
    .fetch_all(pool)
    .await?;
    let ajur = jur
        .iter()
        .map(|j| AdminJuror {
            id: j.id,
            name: j.display_name.clone(),
            active: j.active,
            claimed: j.claimed_at.is_some(),
            online: online.contains(&j.id),
            scored: results
                .matrix
                .values()
                .filter(|m| m.get(&j.id).copied().flatten().is_some())
                .count() as i64,
            invite_expires_at: invites.iter().find(|i| i.0 == j.id).map(|i| i.1),
        })
        .collect();
    let notices: Vec<(i64, String, String, String, i64)> = sqlx::query_as(
        "select id, kind, title, body, created_at from dd_notices where event_id = $1 and target = 'admin'
          order by id desc limit 30",
    )
    .bind(ev.id)
    .fetch_all(pool)
    .await?;
    let s = AdminState {
        event_id: ev.id,
        program_id: ev.program_id,
        program_name: ev.program_name.clone(),
        archived: ev.archived,
        org_slug: ev.org_slug.clone(),
        settings: ev.settings(),
        locked: ev.locked,
        criteria: crit,
        teams: ateams,
        jurors: ajur,
        results,
        progress: hub.progress(ev.id),
        stage: repo::stage(pool, ev).await?,
        reveal: repo::reveal_admin(pool, ev).await?,
        juror_pick_link: ev
            .juror_pick_code
            .as_ref()
            .map(|c| format!("{base}/jp/{c}")),
        pptx: soffice().is_some(),
        notices: notices
            .into_iter()
            .map(|(id, kind, title, body, at)| Notice {
                id,
                kind,
                title,
                body,
                at,
            })
            .collect(),
        final_order: ev.final_order_ids(),
    };
    Ok(ok(s))
}

#[derive(Deserialize, Default)]
pub struct SettingsIn {
    pub name: Option<String>,
    pub date: Option<String>,
    pub pitch_sec: Option<i64>,
    pub qa_sec: Option<i64>,
    pub include_entry: Option<bool>,
    pub entry_max: Option<f64>,
    pub show_juror_total: Option<bool>,
    pub min_jurors_for_rank: Option<i64>,
    pub feedback_tags: Option<Vec<String>>,
    /// Some(None) clears the deadline.
    #[serde(default, deserialize_with = "double_opt")]
    pub upload_deadline: Option<Option<i64>>,
    pub jurors_see_materials: Option<bool>,
    pub last5: Option<bool>,
    pub sound: Option<bool>,
    pub team_slides: Option<bool>,
    pub reveal_top: Option<i64>,
    pub reveal_batch: Option<i64>,
    pub reveal_hide_scores: Option<bool>,
}

fn double_opt<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
    Ok(Some(Option::<i64>::deserialize(d)?))
}

pub async fn settings(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<SettingsIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let ev = &c.ev;
    let s = ev.settings();
    let name = b.name.map(|x| x.trim().to_string()).unwrap_or(s.name);
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiErr::bad("dd.err.name"));
    }
    let date: String = b.date.unwrap_or(s.date).chars().take(40).collect();
    let pitch = b.pitch_sec.unwrap_or(s.pitch_sec);
    let qa = b.qa_sec.unwrap_or(s.qa_sec);
    if !(10..=3600).contains(&pitch) || !(0..=3600).contains(&qa) {
        return Err(ApiErr::bad("dd.err.duration"));
    }
    let entry_max = b.entry_max.unwrap_or(s.entry_max);
    if !(0.0..=1000.0).contains(&entry_max) {
        return Err(ApiErr::bad("dd.err.entry"));
    }
    let tags: Vec<String> = b
        .feedback_tags
        .unwrap_or(s.feedback_tags)
        .into_iter()
        .map(|t| t.trim().chars().take(80).collect::<String>())
        .filter(|t| !t.is_empty())
        .take(30)
        .collect();
    let min_j = b
        .min_jurors_for_rank
        .unwrap_or(s.min_jurors_for_rank)
        .clamp(1, 50);
    let deadline = b.upload_deadline.unwrap_or(s.upload_deadline);
    sqlx::query(
        "update dd_events set name = $2, date = $3, pitch_sec = $4, qa_sec = $5, include_entry = $6,
            entry_max = $7, show_juror_total = $8, min_jurors_for_rank = $9, feedback_tags = $10,
            upload_deadline = $11, jurors_see_materials = $12, last5_fx = $13, stage_sound = $14,
            team_slide_control = $15, reveal_top = $16, reveal_batch = $17, reveal_hide_scores = $18
          where id = $1",
    )
    .bind(ev.id)
    .bind(&name)
    .bind(&date)
    .bind(pitch as i32)
    .bind(qa as i32)
    .bind(b.include_entry.unwrap_or(s.include_entry))
    .bind(entry_max)
    .bind(b.show_juror_total.unwrap_or(s.show_juror_total))
    .bind(min_j as i32)
    .bind(json!(tags))
    .bind(deadline)
    .bind(b.jurors_see_materials.unwrap_or(s.jurors_see_materials))
    .bind(b.last5.unwrap_or(s.last5))
    .bind(b.sound.unwrap_or(s.sound))
    .bind(b.team_slides.unwrap_or(s.team_slides))
    .bind(reveal::clamp_top(b.reveal_top.unwrap_or(s.reveal_top)) as i32)
    .bind(reveal::clamp_batch(b.reveal_batch.unwrap_or(s.reveal_batch)) as i32)
    .bind(b.reveal_hide_scores.unwrap_or(s.reveal_hide_scores))
    .execute(&st.pool)
    .await?;
    hub.send(ev.id, Aud::All, &WsMsg::Config);
    push_stage(&st.pool, &hub, ev.id).await?;
    push_reveal(&st.pool, &hub, ev.id).await?;
    Ok(done())
}

#[derive(Deserialize)]
pub struct CriterionIn {
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub max_score: i64,
}

pub async fn criterion_save(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<CriterionIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let name = b.name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiErr::bad("dd.err.name"));
    }
    if !(1..=100).contains(&b.max_score) {
        return Err(ApiErr::bad("dd.err.max"));
    }
    let desc: String = b.description.trim().chars().take(1000).collect();
    let id = match b.id {
        Some(id) => {
            let r = sqlx::query(
                "update dd_criteria set name = $3, description = $4, max_score = $5 where id = $1 and event_id = $2",
            )
            .bind(id)
            .bind(c.ev.id)
            .bind(name)
            .bind(&desc)
            .bind(b.max_score as i32)
            .execute(&st.pool)
            .await?;
            if r.rows_affected() == 0 {
                return Err(ApiErr::not_found());
            }
            id
        }
        None => {
            let key = format!("c{}", random_token(4));
            let (id,): (i64,) = sqlx::query_as(
                "insert into dd_criteria (org_id, event_id, key, name, description, max_score, order_index)
                 values ($1, $2, $3, $4, $5, $6, (select coalesce(max(order_index), -1) + 1 from dd_criteria where event_id = $2))
                 returning id",
            )
            .bind(c.ev.org_id)
            .bind(c.ev.id)
            .bind(key)
            .bind(name)
            .bind(&desc)
            .bind(b.max_score as i32)
            .fetch_one(&st.pool)
            .await?;
            id
        }
    };
    hub.send(c.ev.id, Aud::All, &WsMsg::Config);
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Results);
    Ok(ok(json!({"id": id})))
}

#[derive(Deserialize)]
pub struct IdIn {
    pub id: i64,
}

#[derive(Deserialize)]
pub struct MoveIn {
    pub id: i64,
    pub dir: i64,
}

pub async fn criterion_delete(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<IdIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let r = sqlx::query("delete from dd_criteria where id = $1 and event_id = $2")
        .bind(b.id)
        .bind(c.ev.id)
        .execute(&st.pool)
        .await?;
    if r.rows_affected() == 0 {
        return Err(ApiErr::not_found());
    }
    hub.send(c.ev.id, Aud::All, &WsMsg::Config);
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Results);
    Ok(done())
}

/// Swap with the neighbour in display order (dir -1 up, +1 down); renumbers 0..n.
async fn move_row(pool: &PgPool, table: &str, event: i64, id: i64, dir: i64) -> ApiResult<()> {
    let ids: Vec<(i64,)> = sqlx::query_as(&format!(
        "select id from {table} where event_id = $1 order by order_index, id"
    ))
    .bind(event)
    .fetch_all(pool)
    .await?;
    let mut ids: Vec<i64> = ids.into_iter().map(|r| r.0).collect();
    let Some(i) = ids.iter().position(|x| *x == id) else {
        return Err(ApiErr::not_found());
    };
    let j = i as i64 + dir.signum();
    if j >= 0 && (j as usize) < ids.len() {
        ids.swap(i, j as usize);
    }
    let mut tx = pool.begin().await?;
    for (k, id) in ids.iter().enumerate() {
        sqlx::query(&format!(
            "update {table} set order_index = $3 where id = $1 and event_id = $2"
        ))
        .bind(id)
        .bind(event)
        .bind(k as i32)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn criterion_move(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<MoveIn>,
) -> ApiResult<Response> {
    c.writable()?;
    move_row(&st.pool, "dd_criteria", c.ev.id, b.id, b.dir).await?;
    hub.send(c.ev.id, Aud::All, &WsMsg::Config);
    Ok(done())
}

#[derive(Deserialize)]
pub struct TeamIn {
    pub id: Option<i64>,
    pub name: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub entry_score: Option<f64>,
    #[serde(default)]
    pub active: Option<bool>,
}

pub async fn team_save(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<TeamIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let name = b.name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiErr::bad("dd.err.name"));
    }
    let project: String = b.project.trim().chars().take(200).collect();
    if let Some(e) = b.entry_score {
        if !e.is_finite() || e < 0.0 || e > c.ev.entry_max {
            return Err(ApiErr::bad("dd.err.entry"));
        }
    }
    let id = match b.id {
        Some(id) => {
            let r = sqlx::query(
                "update dd_teams set name = $3, project = $4, entry_score = $5, active = coalesce($6, active)
                  where id = $1 and event_id = $2",
            )
            .bind(id)
            .bind(c.ev.id)
            .bind(name)
            .bind(&project)
            .bind(b.entry_score)
            .bind(b.active)
            .execute(&st.pool)
            .await?;
            if r.rows_affected() == 0 {
                return Err(ApiErr::not_found());
            }
            id
        }
        None => {
            let (id,): (i64,) = sqlx::query_as(
                "insert into dd_teams (org_id, event_id, name, project, entry_score, order_index, created_at)
                 values ($1, $2, $3, $4, $5, (select coalesce(max(order_index), -1) + 1 from dd_teams where event_id = $2), $6)
                 returning id",
            )
            .bind(c.ev.org_id)
            .bind(c.ev.id)
            .bind(name)
            .bind(&project)
            .bind(b.entry_score)
            .bind(now_ms())
            .fetch_one(&st.pool)
            .await?;
            id
        }
    };
    hub.send(c.ev.id, Aud::All, &WsMsg::Config);
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Results);
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(ok(json!({"id": id})))
}

async fn history_marker(
    pool: &PgPool,
    ev: &EventRow,
    kind: &str,
    actor: &str,
    count: i64,
    juror: Option<(i64, String)>,
    team: Option<(i64, String)>,
) -> ApiResult<()> {
    sqlx::query(
        "insert into dd_score_history (org_id, event_id, kind, juror_id, juror_name, team_id, team_name, actor_name, count, created_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(ev.org_id)
    .bind(ev.id)
    .bind(kind)
    .bind(juror.as_ref().map(|j| j.0))
    .bind(juror.map(|j| j.1).unwrap_or_default())
    .bind(team.as_ref().map(|t| t.0))
    .bind(team.map(|t| t.1).unwrap_or_default())
    .bind(actor)
    .bind(count as i32)
    .bind(now_ms())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn team_delete(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<IdIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let t = repo::team(&st.pool, c.ev.id, b.id)
        .await?
        .ok_or_else(ApiErr::not_found)?;
    let (n,): (i64,) = sqlx::query_as("select count(*) from dd_scores where team_id = $1")
        .bind(t.id)
        .fetch_one(&st.pool)
        .await?;
    if n > 0 {
        history_marker(
            &st.pool,
            &c.ev,
            "team.delete",
            &c.ctx.full_name,
            n,
            None,
            Some((t.id, t.name.clone())),
        )
        .await?;
    }
    sqlx::query(
        "update dd_events set current_team_id = null where id = $1 and current_team_id = $2",
    )
    .bind(c.ev.id)
    .bind(t.id)
    .execute(&st.pool)
    .await?;
    sqlx::query("delete from dd_teams where id = $1 and event_id = $2")
        .bind(t.id)
        .bind(c.ev.id)
        .execute(&st.pool)
        .await?;
    hub.send(c.ev.id, Aud::All, &WsMsg::Config);
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Results);
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

pub async fn team_move(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<MoveIn>,
) -> ApiResult<Response> {
    c.writable()?;
    move_row(&st.pool, "dd_teams", c.ev.id, b.id, b.dir).await?;
    hub.send(c.ev.id, Aud::All, &WsMsg::Config);
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

/// Issues a new sign-in code for a team (the old one stops working).
pub async fn issue_team_code(pool: &PgPool, ev: &EventRow, team: i64) -> ApiResult<String> {
    for _ in 0..5 {
        let code = repo::new_team_code();
        let r = sqlx::query(
            "update dd_teams set code = $3, code_hash = $4 where id = $1 and event_id = $2",
        )
        .bind(team)
        .bind(ev.id)
        .bind(&code)
        .bind(repo::team_code_hash(&code))
        .execute(pool)
        .await;
        match r {
            Ok(r) if r.rows_affected() == 0 => return Err(ApiErr::not_found()),
            Ok(_) => return Ok(code),
            Err(sqlx::Error::Database(d)) if d.code().as_deref() == Some("23505") => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(ApiErr::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "err.internal",
    ))
}

pub async fn team_code(
    State(st): State<AppState>,
    headers: HeaderMap,
    c: Coord,
    Json(b): Json<IdIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let code = issue_team_code(&st.pool, &c.ev, b.id).await?;
    let link = format!("{}/t/{}", base_url(&headers), repo::pretty_code(&code));
    Ok(ok(
        json!({"code": repo::pretty_code(&code), "link": link, "qr_svg": qr::svg(&link)}),
    ))
}

/// Adds the programme's teams (F1) that are not in the DemoDay yet; they stay linked for the ranking.
pub async fn teams_import(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
) -> ApiResult<Response> {
    c.writable()?;
    let r = sqlx::query(
        "insert into dd_teams (org_id, event_id, team_id, name, order_index, created_at)
         select $1, $2, t.id, t.name,
                (select coalesce(max(order_index), -1) from dd_teams where event_id = $2) + row_number() over (order by t.name),
                $4
           from teams t where t.program_id = $3
            and not exists (select 1 from dd_teams d where d.event_id = $2 and d.team_id = t.id)",
    )
    .bind(c.ev.org_id)
    .bind(c.ev.id)
    .bind(c.ev.program_id)
    .bind(now_ms())
    .execute(&st.pool)
    .await?;
    hub.send(c.ev.id, Aud::All, &WsMsg::Config);
    Ok(ok(json!({"added": r.rows_affected()})))
}

pub async fn team_upload(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    Path(id): Path<i64>,
    c: Coord,
    mp: Multipart,
) -> ApiResult<Response> {
    c.writable()?;
    let t = repo::team(&st.pool, c.ev.id, id)
        .await?
        .ok_or_else(ApiErr::not_found)?;
    let f = super::files::save_presentation(&st, &c.ev, &t, mp, "admin").await?;
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Config);
    if c.ev.current_team_id == Some(t.id) {
        push_stage(&st.pool, &hub, c.ev.id).await?;
    }
    Ok(ok(f.info(format!("/dd/api/admin/file/{}", f.id))))
}

pub async fn file(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    c: Coord,
) -> ApiResult<Response> {
    let f = repo::file(&st.pool, c.ev.id, id)
        .await?
        .ok_or_else(ApiErr::not_found)?;
    super::files::serve(&st, &f).await
}

#[derive(Deserialize, Default)]
pub struct JurorAddIn {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub ttl_h: Option<i64>,
}

fn ttl_ms(h: Option<i64>) -> i64 {
    match h {
        Some(72) => 72 * 3600 * 1000,
        _ => 24 * 3600 * 1000,
    }
}

/// New one-time invite for a juror; earlier unused invites are revoked.
pub async fn new_invite(
    pool: &PgPool,
    ev: &EventRow,
    juror: i64,
    name: &str,
    ttl: i64,
    base: &str,
) -> ApiResult<Invite> {
    let token = random_token(16);
    let now = now_ms();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "update dd_invites set revoked_at = $2 where juror_id = $1 and used_at is null and revoked_at is null",
    )
    .bind(juror)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into dd_invites (org_id, event_id, juror_id, token_hash, created_at, expires_at)
         values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(ev.org_id)
    .bind(ev.id)
    .bind(juror)
    .bind(token_hash(&token))
    .bind(now)
    .bind(now + ttl)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let link = format!("{base}/j/{token}");
    Ok(Invite {
        juror_id: juror,
        name: name.to_string(),
        qr_svg: qr::svg(&link),
        link,
        expires_at: now + ttl,
    })
}

pub async fn juror_add(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    headers: HeaderMap,
    c: Coord,
    body: Option<Json<JurorAddIn>>,
) -> ApiResult<Response> {
    c.writable()?;
    let b = body.map(|b| b.0).unwrap_or_default();
    let (n,): (i64,) = sqlx::query_as("select count(*) from dd_jurors where event_id = $1")
        .bind(c.ev.id)
        .fetch_one(&st.pool)
        .await?;
    if n >= 200 {
        return Err(ApiErr::bad("dd.err.too_many"));
    }
    let name = b
        .name
        .map(|s| s.trim().chars().take(80).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Münsif {}", n + 1));
    let (id,): (i64,) = sqlx::query_as(
        "insert into dd_jurors (org_id, event_id, display_name, created_at) values ($1, $2, $3, $4) returning id",
    )
    .bind(c.ev.org_id)
    .bind(c.ev.id)
    .bind(&name)
    .bind(now_ms())
    .fetch_one(&st.pool)
    .await?;
    let inv = new_invite(
        &st.pool,
        &c.ev,
        id,
        &name,
        ttl_ms(b.ttl_h),
        &base_url(&headers),
    )
    .await?;
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Config);
    Ok(ok(inv))
}

#[derive(Deserialize)]
pub struct InviteIn {
    pub id: i64,
    #[serde(default)]
    pub ttl_h: Option<i64>,
}

pub async fn juror_invite(
    State(st): State<AppState>,
    headers: HeaderMap,
    c: Coord,
    Json(b): Json<InviteIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let row: Option<(String,)> =
        sqlx::query_as("select display_name from dd_jurors where id = $1 and event_id = $2")
            .bind(b.id)
            .bind(c.ev.id)
            .fetch_optional(&st.pool)
            .await?;
    let (name,) = row.ok_or_else(ApiErr::not_found)?;
    let inv = new_invite(
        &st.pool,
        &c.ev,
        b.id,
        &name,
        ttl_ms(b.ttl_h),
        &base_url(&headers),
    )
    .await?;
    Ok(ok(inv))
}

#[derive(Deserialize)]
pub struct JurorSaveIn {
    pub id: i64,
    pub name: Option<String>,
    pub active: Option<bool>,
}

pub async fn juror_save(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<JurorSaveIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let name = b
        .name
        .map(|s| s.trim().chars().take(80).collect::<String>())
        .filter(|s| !s.is_empty());
    let r = sqlx::query(
        "update dd_jurors set display_name = coalesce($3, display_name), active = coalesce($4, active)
          where id = $1 and event_id = $2",
    )
    .bind(b.id)
    .bind(c.ev.id)
    .bind(name)
    .bind(b.active)
    .execute(&st.pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiErr::not_found());
    }
    if b.active == Some(false) {
        sqlx::query("delete from dd_juror_sessions where juror_id = $1")
            .bind(b.id)
            .execute(&st.pool)
            .await?;
        hub.send(c.ev.id, Aud::Juror(b.id), &WsMsg::Bye);
    }
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Config);
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Results);
    Ok(done())
}

pub async fn juror_delete(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<IdIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let row: Option<(String,)> =
        sqlx::query_as("select display_name from dd_jurors where id = $1 and event_id = $2")
            .bind(b.id)
            .bind(c.ev.id)
            .fetch_optional(&st.pool)
            .await?;
    let (name,) = row.ok_or_else(ApiErr::not_found)?;
    let (n,): (i64,) = sqlx::query_as("select count(*) from dd_scores where juror_id = $1")
        .bind(b.id)
        .fetch_one(&st.pool)
        .await?;
    if n > 0 {
        history_marker(
            &st.pool,
            &c.ev,
            "juror.delete",
            &c.ctx.full_name,
            n,
            Some((b.id, name)),
            None,
        )
        .await?;
    }
    sqlx::query("delete from dd_jurors where id = $1 and event_id = $2")
        .bind(b.id)
        .bind(c.ev.id)
        .execute(&st.pool)
        .await?;
    hub.send(c.ev.id, Aud::Juror(b.id), &WsMsg::Bye);
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Config);
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Results);
    Ok(done())
}

#[derive(Deserialize, Default)]
pub struct BulkIn {
    #[serde(default)]
    pub ttl_h: Option<i64>,
}

/// New invites for every active juror nobody has signed in to yet (for the printed sheet).
pub async fn jurors_bulk(
    State(st): State<AppState>,
    headers: HeaderMap,
    c: Coord,
    body: Option<Json<BulkIn>>,
) -> ApiResult<Response> {
    c.writable()?;
    let ttl = ttl_ms(body.and_then(|b| b.0.ttl_h));
    let base = base_url(&headers);
    let mut out = Vec::new();
    for j in repo::jurors(&st.pool, c.ev.id).await? {
        if j.active && j.claimed_at.is_none() {
            out.push(new_invite(&st.pool, &c.ev, j.id, &j.display_name, ttl, &base).await?);
        }
    }
    Ok(ok(out))
}

#[derive(Deserialize)]
pub struct OnIn {
    pub on: bool,
}

/// Shared juror QR (`/jp/<code>`): each juror who scans it takes the next free seat.
pub async fn juror_pick(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    headers: HeaderMap,
    c: Coord,
    Json(b): Json<OnIn>,
) -> ApiResult<Response> {
    c.writable()?;
    if !b.on {
        sqlx::query(
            "update dd_events set juror_pick_code = null, juror_pick_hash = null where id = $1",
        )
        .bind(c.ev.id)
        .execute(&st.pool)
        .await?;
        hub.send(c.ev.id, Aud::Admin, &WsMsg::Config);
        return Ok(ok(json!({"link": null})));
    }
    let code = app::ssr::auth::random_code(10);
    sqlx::query("update dd_events set juror_pick_code = $2, juror_pick_hash = $3 where id = $1")
        .bind(c.ev.id)
        .bind(&code)
        .bind(repo::juror_pick_hash(&code))
        .execute(&st.pool)
        .await?;
    let link = format!("{}/jp/{code}", base_url(&headers));
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Config);
    Ok(ok(json!({"link": link, "qr_svg": qr::svg(&link)})))
}

#[derive(Deserialize)]
pub struct StageTeamIn {
    pub team_id: Option<i64>,
}

async fn set_stage_team(pool: &PgPool, ev: &EventRow, team: Option<i64>) -> ApiResult<()> {
    if let Some(t) = team {
        let tr = repo::team(pool, ev.id, t)
            .await?
            .ok_or_else(ApiErr::not_found)?;
        if !tr.active {
            return Err(ApiErr::bad("dd.err.inactive"));
        }
    }
    let now = now_ms();
    let t = timer::apply(
        &ev.timer(),
        if team.is_some() {
            TimerAction::Reset
        } else {
            TimerAction::Stop
        },
        now,
    );
    sqlx::query(
        "update dd_events set current_team_id = $2, stage_slide = 1, timer_visible = $3, timer_running = $4,
            timer_offset_sec = $5, timer_anchor_at = $6, live_at = $7 where id = $1",
    )
    .bind(ev.id)
    .bind(team)
    .bind(t.visible)
    .bind(t.running)
    .bind(t.offset_sec)
    .bind(t.anchor_at)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn stage_team(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<StageTeamIn>,
) -> ApiResult<Response> {
    c.writable()?;
    set_stage_team(&st.pool, &c.ev, b.team_id).await?;
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

#[derive(Deserialize)]
pub struct DirIn {
    pub dir: i64,
}

pub async fn stage_step(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<DirIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let teams: Vec<i64> = repo::teams(&st.pool, c.ev.id)
        .await?
        .into_iter()
        .filter(|t| t.active)
        .map(|t| t.id)
        .collect();
    if teams.is_empty() {
        return Err(ApiErr::bad("dd.err.no_teams"));
    }
    let cur =
        c.ev.current_team_id
            .and_then(|id| teams.iter().position(|x| *x == id));
    let next = match cur {
        None => {
            if b.dir >= 0 {
                Some(teams[0])
            } else {
                teams.last().copied()
            }
        }
        Some(i) => {
            let j = i as i64 + b.dir.signum();
            if j < 0 || j as usize >= teams.len() {
                None
            } else {
                Some(teams[j as usize])
            }
        }
    };
    set_stage_team(&st.pool, &c.ev, next).await?;
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

#[derive(Deserialize)]
pub struct SlideIn {
    #[serde(default)]
    pub delta: Option<i64>,
    #[serde(default)]
    pub set: Option<i64>,
}

/// Moves the slide of the team presentation on stage (clamped to its pages when known).
pub async fn move_slide(
    pool: &PgPool,
    ev: &EventRow,
    delta: Option<i64>,
    set: Option<i64>,
) -> ApiResult<i64> {
    let pages = match ev.current_team_id {
        Some(t) => repo::active_presentation(pool, t)
            .await?
            .and_then(|f| f.pages)
            .map(|p| p as i64),
        None => None,
    };
    let cur = ev.stage_slide.max(1) as i64;
    let mut next = match (set, delta) {
        (Some(s), _) => s,
        (None, Some(d)) => cur + d.clamp(-50, 50),
        _ => cur,
    };
    next = next.max(1);
    if let Some(p) = pages {
        next = next.min(p.max(1));
    }
    sqlx::query("update dd_events set stage_slide = $2, live_at = $3 where id = $1")
        .bind(ev.id)
        .bind(next as i32)
        .bind(now_ms())
        .execute(pool)
        .await?;
    Ok(next)
}

pub async fn stage_slide(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<SlideIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let s = move_slide(&st.pool, &c.ev, b.delta, b.set).await?;
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(ok(json!({"slide": s})))
}

#[derive(Deserialize)]
pub struct ModeIn {
    pub mode: String,
}

pub async fn stage_mode(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<ModeIn>,
) -> ApiResult<Response> {
    c.writable()?;
    if b.mode != "auto" && b.mode != "timer" {
        return Err(ApiErr::bad("dd.err.mode"));
    }
    sqlx::query("update dd_events set stage_mode = $2, live_at = $3 where id = $1")
        .bind(c.ev.id)
        .bind(&b.mode)
        .bind(now_ms())
        .execute(&st.pool)
        .await?;
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

#[derive(Deserialize)]
pub struct TimerIn {
    pub action: String,
}

pub async fn timer(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<TimerIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let a = TimerAction::parse(&b.action).ok_or_else(|| ApiErr::bad("dd.err.action"))?;
    let t = timer::apply(&c.ev.timer(), a, now_ms());
    repo::save_timer(&st.pool, c.ev.id, &t).await?;
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

#[derive(Deserialize)]
pub struct AdjustIn {
    #[serde(default)]
    pub add_sec: Option<f64>,
    #[serde(default)]
    pub set_remaining: Option<f64>,
}

pub async fn timer_adjust(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<AdjustIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let add = b.add_sec.map(|v| v.clamp(-600.0, 600.0));
    let set = b.set_remaining.map(|v| v.clamp(0.0, 3600.0));
    let t = timer::adjust(&c.ev.timer(), now_ms(), add, set);
    repo::save_timer(&st.pool, c.ev.id, &t).await?;
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

#[derive(Deserialize)]
pub struct LockIn {
    pub locked: bool,
}

pub async fn lock(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<LockIn>,
) -> ApiResult<Response> {
    c.writable()?;
    sqlx::query("update dd_events set locked = $2 where id = $1")
        .bind(c.ev.id)
        .bind(b.locked)
        .execute(&st.pool)
        .await?;
    hub.send(c.ev.id, Aud::All, &WsMsg::Locked { locked: b.locked });
    push_stage(&st.pool, &hub, c.ev.id).await?;
    Ok(done())
}

/// Reminds jurors who have no complete score for the team on stage.
pub async fn nudge(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
) -> ApiResult<Response> {
    c.writable()?;
    let team =
        c.ev.current_team_id
            .ok_or_else(|| ApiErr::bad("dd.err.no_stage"))?;
    let r = repo::results(&st.pool, &c.ev).await?;
    let jur = repo::jurors(&st.pool, c.ev.id).await?;
    let m = r.matrix.get(&team);
    let mut n = 0;
    for j in jur.iter().filter(|j| j.active) {
        if m.and_then(|m| m.get(&j.id).copied().flatten()).is_none() {
            hub.send(c.ev.id, Aud::Juror(j.id), &WsMsg::Nudge { team_id: team });
            n += 1;
        }
    }
    Ok(ok(json!({"sent": n})))
}

#[derive(Deserialize)]
pub struct RevealIn {
    pub op: String,
}

pub async fn reveal(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<RevealIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let ev = &c.ev;
    let pool = &st.pool;
    let snap = ev.snapshot();
    let total = snap
        .as_ref()
        .map(|s| reveal::steps(&s.entries, s.top, s.batch).len())
        .unwrap_or(0) as i32;
    match b.op.as_str() {
        "enable" => {
            // freezes the ranking at this moment and closes scoring
            let s = match snap {
                Some(s) => s,
                None => repo::make_snapshot(pool, ev).await?,
            };
            sqlx::query(
                "update dd_events set reveal_enabled = true, reveal_snapshot = $2, locked = true where id = $1",
            )
            .bind(ev.id)
            .bind(serde_json::to_value(&s).unwrap_or(Value::Null))
            .execute(pool)
            .await?;
            hub.send(ev.id, Aud::All, &WsMsg::Locked { locked: true });
        }
        "disable" => {
            sqlx::query("update dd_events set reveal_enabled = false where id = $1")
                .bind(ev.id)
                .execute(pool)
                .await?;
        }
        "next" | "back" => {
            if !ev.reveal_enabled {
                return Err(ApiErr::bad("dd.err.reveal_off"));
            }
            let step = if b.op == "next" {
                (ev.reveal_step + 1).min(total)
            } else {
                (ev.reveal_step - 1).max(0)
            };
            sqlx::query("update dd_events set reveal_step = $2 where id = $1")
                .bind(ev.id)
                .bind(step)
                .execute(pool)
                .await?;
        }
        "reset" => {
            let s = repo::make_snapshot(pool, ev).await?;
            sqlx::query("update dd_events set reveal_step = 0, reveal_snapshot = $2 where id = $1")
                .bind(ev.id)
                .bind(serde_json::to_value(&s).unwrap_or(Value::Null))
                .execute(pool)
                .await?;
        }
        _ => return Err(ApiErr::bad("dd.err.action")),
    }
    push_reveal(pool, &hub, ev.id).await?;
    hub.send(ev.id, Aud::Admin, &WsMsg::Results);
    Ok(done())
}

#[derive(Deserialize)]
pub struct OrderIn {
    pub order: Option<Vec<i64>>,
}

/// Jurors' final decision: the coordinator's order replaces the score order in the reveal.
pub async fn final_order(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    c: Coord,
    Json(b): Json<OrderIn>,
) -> ApiResult<Response> {
    c.writable()?;
    let teams: Vec<i64> = repo::teams(&st.pool, c.ev.id)
        .await?
        .iter()
        .map(|t| t.id)
        .collect();
    let order = b.order.filter(|o| !o.is_empty());
    if let Some(o) = &order {
        if o.iter().any(|id| !teams.contains(id)) {
            return Err(ApiErr::not_found());
        }
    }
    sqlx::query("update dd_events set final_order = $2 where id = $1")
        .bind(c.ev.id)
        .bind(order.map(|o| json!(o)))
        .execute(&st.pool)
        .await?;
    hub.send(c.ev.id, Aud::Admin, &WsMsg::Results);
    Ok(done())
}

#[derive(Deserialize, Default)]
pub struct HistoryQ {
    pub juror: Option<i64>,
    pub team: Option<i64>,
    pub limit: Option<i64>,
}

pub async fn history_rows(pool: &PgPool, event: i64, q: &HistoryQ) -> ApiResult<Vec<HistoryRow>> {
    type R = (
        i64,
        String,
        i64,
        Option<i64>,
        String,
        Option<i64>,
        String,
        Value,
        Option<f64>,
        String,
        Value,
        String,
        Option<i32>,
        Option<Value>,
        Option<f64>,
    );
    let rows: Vec<R> = sqlx::query_as(
        "with h as (
            select *, case when kind in ('submit', 'update') then lag(vals) over w end as prev_vals,
                      case when kind in ('submit', 'update') then lag(total) over w end as prev_total
              from dd_score_history where event_id = $1
            window w as (partition by kind in ('submit', 'update'), juror_id, team_id order by id))
         select id, kind, created_at, juror_id, juror_name, team_id, team_name, vals, total, note, tags,
                actor_name, count, prev_vals, prev_total
           from h where ($2::bigint is null or juror_id = $2) and ($3::bigint is null or team_id = $3)
          order by id desc limit $4",
    )
    .bind(event)
    .bind(q.juror)
    .bind(q.team)
    .bind(q.limit.unwrap_or(500).clamp(1, 20000))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let is_update = r.1 == "update";
            let prev: Option<Vec<(String, f64)>> = if is_update {
                r.13.as_ref().and_then(|v| v.as_array()).map(|a| {
                    a.iter()
                        .filter_map(|x| {
                            Some((x.get("key")?.as_str()?.to_string(), x.get("v")?.as_f64()?))
                        })
                        .collect()
                })
            } else {
                None
            };
            let values =
                r.7.as_array()
                    .map(|a| {
                        a.iter()
                            .map(|x| {
                                let key = x
                                    .get("key")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let v = x.get("v").and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
                                let p = prev
                                    .as_ref()
                                    .and_then(|p| p.iter().find(|(k, _)| *k == key).map(|x| x.1))
                                    .filter(|p| *p != v);
                                HistoryValue {
                                    name: x
                                        .get("name")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or(&key)
                                        .to_string(),
                                    max: x.get("max").and_then(|v| v.as_f64()),
                                    key,
                                    v,
                                    prev: p,
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
            HistoryRow {
                id: r.0,
                kind: r.1,
                at: r.2,
                juror_id: r.3,
                juror_name: r.4,
                team_id: r.5,
                team_name: r.6,
                values,
                total: r.8,
                prev_total: if prev.is_some() { r.14 } else { None },
                note: r.9,
                tags: repo::str_list(&r.10),
                actor_name: r.11,
                count: r.12.map(|c| c as i64),
            }
        })
        .collect())
}

pub async fn history(
    State(st): State<AppState>,
    Query(q): Query<HistoryQ>,
    c: Coord,
) -> ApiResult<Response> {
    Ok(ok(history_rows(&st.pool, c.ev.id, &q).await?))
}

/// Printable QR sheet: every active team gets a sign-in code (created when missing).
pub async fn qr_sheet(
    State(st): State<AppState>,
    headers: HeaderMap,
    c: Coord,
) -> ApiResult<Response> {
    let base = base_url(&headers);
    let mut cards = Vec::new();
    for t in repo::teams(&st.pool, c.ev.id).await? {
        if !t.active {
            continue;
        }
        let code = match t.code {
            Some(c) => c,
            None if !c.ev.archived => issue_team_code(&st.pool, &c.ev, t.id).await?,
            None => continue,
        };
        let link = format!("{base}/t/{}", repo::pretty_code(&code));
        cards.push(QrCard {
            title: t.name.clone(),
            sub: t.project.clone(),
            qr_svg: qr::svg(&link),
            code: repo::pretty_code(&code),
            link,
        });
    }
    Ok(ok(QrSheet {
        event_name: c.ev.name.clone(),
        teams: cards,
        jurors: Vec::new(),
    }))
}
