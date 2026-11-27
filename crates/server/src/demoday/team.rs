//! Teams: sign-in with the team link / code (`/t/<code>`), the team panel
//! (deadline, running order, presentation upload) and slide control while
//! the team's own presentation is on stage.

use super::admin::{move_slide, push_stage};
use super::hub::{Aud, Hub};
use super::repo::{self, now_ms};
use super::{ok, set_cookie, ApiErr, ApiResult, TeamS, SESSION_MS, TEAM_COOKIE};
use app::ssr::auth::{random_token, token_hash};
use app::ssr::{cookie_from_headers, AppState};
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::{Extension, Json};
use domain::demoday::api::*;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct LoginIn {
    pub code: String,
}

pub async fn login(State(st): State<AppState>, Json(b): Json<LoginIn>) -> ApiResult<Response> {
    let code = repo::normalize_team_code(&b.code).ok_or_else(|| ApiErr::bad("dd.err.code"))?;
    let row: Option<(i64, i64)> =
        sqlx::query_as("select id, event_id from dd_teams where code_hash = $1")
            .bind(repo::team_code_hash(&code))
            .fetch_optional(&st.pool)
            .await?;
    let (team, event) = row.ok_or_else(|| ApiErr::new(StatusCode::NOT_FOUND, "dd.err.code"))?;
    let ev = repo::event_by_id(&st.pool, event)
        .await?
        .filter(|e| e.usable())
        .ok_or_else(|| ApiErr::new(StatusCode::GONE, "dd.join.closed"))?;
    let token = random_token(32);
    let now = now_ms();
    sqlx::query("insert into dd_team_sessions (id, team_id, created_at, last_seen_at) values ($1, $2, $3, $3)")
        .bind(token_hash(&token))
        .bind(team)
        .bind(now)
        .execute(&st.pool)
        .await?;
    let mut res = ok(json!({"ok": true, "event": ev.name}));
    set_cookie(&mut res, TEAM_COOKIE, &token, SESSION_MS / 1000);
    Ok(res)
}

pub fn deadline_of(ev: &repo::EventRow, team: &repo::TeamRow) -> Option<i64> {
    match (ev.upload_deadline, team.extend_until) {
        (Some(d), Some(x)) => Some(d.max(x)),
        (d, _) => d,
    }
}

pub async fn state(State(st): State<AppState>, t: TeamS) -> ApiResult<Response> {
    let pool = &st.pool;
    let ev = &t.ev;
    let teams = repo::teams(pool, ev.id).await?;
    let active: Vec<&repo::TeamRow> = teams.iter().filter(|x| x.active).collect();
    let pos = active.iter().position(|x| x.id == t.team.id).map(|p| p + 1);
    let cur = ev
        .current_team_id
        .and_then(|c| active.iter().position(|x| x.id == c))
        .map(|p| p + 1);
    let queue = Queue {
        position: pos.unwrap_or(0),
        total: active.len(),
        current: cur.unwrap_or(0),
        on_stage: pos.is_some() && pos == cur,
        ahead: match (pos, cur) {
            (Some(p), Some(c)) if p > c => Some(p - c - 1),
            (Some(p), None) => Some(p - 1),
            _ => None,
        },
    };
    let pres = repo::active_presentation(pool, t.team.id)
        .await?
        .map(|f| f.info(format!("/dd/api/team/file/{}", f.id)));
    let deadline = deadline_of(ev, &t.team);
    let notices: Vec<(i64, String, String, String, i64)> = sqlx::query_as(
        "select id, kind, title, body, created_at from dd_notices where event_id = $1 and target = 'team' and team_id = $2
          order by id desc limit 20",
    )
    .bind(ev.id)
    .bind(t.team.id)
    .fetch_all(pool)
    .await?;
    let stage = repo::stage(pool, ev).await?;
    let has_pres = stage.show.pres.is_some();
    Ok(ok(TeamState {
        id: t.team.id,
        name: t.team.name.clone(),
        project: t.team.project.clone(),
        members: repo::str_list(&t.team.members),
        site_url: t.team.site_url.clone(),
        active: t.team.active,
        event_name: ev.name.clone(),
        event_date: ev.date.clone(),
        deadline,
        uploads_open: deadline.map(|d| now_ms() < d).unwrap_or(true),
        pptx: super::admin::soffice().is_some(),
        max_upload_mb: super::files::MAX_UPLOAD_MB as i64,
        presentation: pres,
        slide_control: queue.on_stage && ev.team_slide_control && has_pres,
        queue,
        stage,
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
        code: t.team.code.as_deref().map(repo::pretty_code),
        order: active.iter().map(|x| x.name.clone()).collect(),
    }))
}

#[derive(Deserialize)]
pub struct ProfileIn {
    pub project: Option<String>,
    pub members: Option<Vec<String>>,
    pub site_url: Option<String>,
}

pub async fn profile(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    t: TeamS,
    Json(b): Json<ProfileIn>,
) -> ApiResult<Response> {
    let project: Option<String> = b.project.map(|p| p.trim().chars().take(200).collect());
    let members: Option<Vec<String>> = b.members.map(|m| {
        m.into_iter()
            .map(|x| x.trim().chars().take(80).collect::<String>())
            .filter(|x| !x.is_empty())
            .take(20)
            .collect()
    });
    let site = match b.site_url.map(|s| s.trim().to_string()) {
        Some(s) if s.is_empty() => Some(String::new()),
        Some(s) if (s.starts_with("https://") || s.starts_with("http://")) && s.len() <= 300 => {
            Some(s)
        }
        Some(_) => return Err(ApiErr::bad("dd.err.url")),
        None => None,
    };
    sqlx::query(
        "update dd_teams set project = coalesce($2, project), members = coalesce($3, members),
            site_url = coalesce($4, site_url) where id = $1",
    )
    .bind(t.team.id)
    .bind(project)
    .bind(members.map(|m| json!(m)))
    .bind(site)
    .execute(&st.pool)
    .await?;
    hub.send(t.ev.id, Aud::Admin, &WsMsg::Config);
    Ok(ok(json!({"ok": true})))
}

pub async fn upload(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    t: TeamS,
    mp: Multipart,
) -> ApiResult<Response> {
    if let Some(d) = deadline_of(&t.ev, &t.team) {
        if now_ms() >= d {
            return Err(ApiErr::new(StatusCode::LOCKED, "dd.err.deadline"));
        }
    }
    let f = super::files::save_presentation(&st, &t.ev, &t.team, mp, "team").await?;
    let title = format!("{} prezentasiya yüklədi", t.team.name);
    sqlx::query(
        "insert into dd_notices (org_id, event_id, target, team_id, kind, title, body, created_at)
         values ($1, $2, 'admin', $3, 'upload', $4, $5, $6)",
    )
    .bind(t.ev.org_id)
    .bind(t.ev.id)
    .bind(t.team.id)
    .bind(&title)
    .bind(&f.orig_name)
    .bind(now_ms())
    .execute(&st.pool)
    .await?;
    hub.send(
        t.ev.id,
        Aud::Admin,
        &WsMsg::Notice {
            title,
            body: f.orig_name.clone(),
        },
    );
    hub.send(t.ev.id, Aud::Admin, &WsMsg::Config);
    if t.ev.current_team_id == Some(t.team.id) {
        push_stage(&st.pool, &hub, t.ev.id).await?;
    }
    Ok(ok(f.info(format!("/dd/api/team/file/{}", f.id))))
}

pub async fn file(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    t: TeamS,
) -> ApiResult<Response> {
    let f = repo::file(&st.pool, t.ev.id, id)
        .await?
        .filter(|f| f.team_id == t.team.id)
        .ok_or_else(ApiErr::not_found)?;
    super::files::serve(&st, &f).await
}

#[derive(Deserialize)]
pub struct SlideIn {
    pub delta: i64,
}

/// The team on stage may turn its own slides (when the coordinator allows it).
pub async fn slide(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    t: TeamS,
    Json(b): Json<SlideIn>,
) -> ApiResult<Response> {
    let ev = &t.ev;
    if ev.current_team_id != Some(t.team.id) || !ev.team_slide_control {
        return Err(ApiErr::forbidden());
    }
    if repo::active_presentation(&st.pool, t.team.id)
        .await?
        .and_then(|f| f.viewable().map(|_| ()))
        .is_none()
    {
        return Err(ApiErr::forbidden());
    }
    let s = move_slide(&st.pool, ev, Some(b.delta.signum()), None).await?;
    push_stage(&st.pool, &hub, ev.id).await?;
    Ok(ok(json!({"slide": s})))
}

pub async fn logout(State(st): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(tok) = cookie_from_headers(&headers, TEAM_COOKIE) {
        sqlx::query("delete from dd_team_sessions where id = $1")
            .bind(token_hash(&tok))
            .execute(&st.pool)
            .await?;
    }
    let mut res = ok(json!({"ok": true}));
    set_cookie(&mut res, TEAM_COOKIE, "", 0);
    Ok(res)
}
