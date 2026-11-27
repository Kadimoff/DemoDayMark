//! Public screens of an organisation (`/o/<slug>/stage|timer|speaker|reveal`):
//! stage + reveal state, the presentation of the team on stage, and clicker
//! keys for a coordinator of that organisation.

use super::admin::{move_slide, push_stage};
use super::hub::Hub;
use super::repo;
use super::{ok, resolve_juror, resolve_team, ApiErr, ApiResult};
use app::ssr::auth::AuthCtx;
use app::ssr::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::{Extension, Json};
use domain::demoday::api::PublicState;
use serde::Deserialize;

pub fn coordinator_of(ctx: Option<&AuthCtx>, org: i64) -> bool {
    ctx.map(|c| c.role == "coordinator" && c.org_id == Some(org))
        .unwrap_or(false)
}

pub async fn state(
    State(st): State<AppState>,
    Path(slug): Path<String>,
    ctx: Option<Extension<AuthCtx>>,
) -> ApiResult<Response> {
    let ev = repo::live_event_for_slug(&st.pool, &slug)
        .await?
        .ok_or_else(ApiErr::not_found)?;
    Ok(ok(PublicState {
        stage: repo::stage(&st.pool, &ev).await?,
        reveal: repo::reveal_public(&ev),
        can_control: coordinator_of(ctx.as_deref(), ev.org_id),
    }))
}

/// A presentation file: public only while its team is on stage; the coordinator,
/// the team itself and (when allowed) jurors of the event may always see it.
pub async fn pres(
    State(st): State<AppState>,
    Path((slug, id)): Path<(String, i64)>,
    headers: HeaderMap,
    ctx: Option<Extension<AuthCtx>>,
) -> ApiResult<Response> {
    let ev = repo::live_event_for_slug(&st.pool, &slug)
        .await?
        .ok_or_else(ApiErr::not_found)?;
    let f = repo::file(&st.pool, ev.id, id)
        .await?
        .ok_or_else(ApiErr::not_found)?;
    let on_stage = ev.current_team_id == Some(f.team_id)
        && repo::active_presentation(&st.pool, f.team_id)
            .await?
            .map(|a| a.id == f.id)
            .unwrap_or(false);
    let allowed = on_stage
        || coordinator_of(ctx.as_deref(), ev.org_id)
        || match resolve_juror(&st, &headers).await {
            Ok(j) => j.ev.id == ev.id && ev.jurors_see_materials,
            Err(_) => false,
        }
        || match resolve_team(&st, &headers).await {
            Ok(t) => t.team.id == f.team_id,
            Err(_) => false,
        };
    if !allowed {
        return Err(ApiErr::not_found());
    }
    super::files::serve(&st, &f).await
}

#[derive(Deserialize)]
pub struct ClickIn {
    pub delta: i64,
}

/// Clicker keys on the projector: only a coordinator of this organisation.
pub async fn clicker(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    Path(slug): Path<String>,
    ctx: Option<Extension<AuthCtx>>,
    Json(b): Json<ClickIn>,
) -> ApiResult<Response> {
    let ev = repo::live_event_for_slug(&st.pool, &slug)
        .await?
        .ok_or_else(ApiErr::not_found)?;
    if !coordinator_of(ctx.as_deref(), ev.org_id) {
        return Err(ApiErr::forbidden());
    }
    let s = move_slide(&st.pool, &ev, Some(b.delta.signum()), None).await?;
    push_stage(&st.pool, &hub, ev.id).await?;
    Ok(ok(serde_json::json!({"slide": s})))
}

/// Old munsif.im screen addresses without an organisation (`/stage`, `/timer`,
/// `/speaker`, `/reveal`, `/stage/demo`): printed QR codes and projector
/// bookmarks keep working. Goes to `DD_DEFAULT_ORG` if set, else to the only
/// organisation with an active DemoDay; otherwise 404.
pub async fn legacy_screen(
    State(st): State<AppState>,
    uri: axum::http::Uri,
) -> ApiResult<Response> {
    use axum::response::{IntoResponse, Redirect};
    let page = match uri.path() {
        "/stage" | "/stage/demo" => "stage",
        "/timer" => "timer",
        "/speaker" => "speaker",
        "/reveal" => "reveal",
        _ => return Err(ApiErr::not_found()),
    };
    let slug = match std::env::var("DD_DEFAULT_ORG")
        .ok()
        .filter(|s| !s.trim().is_empty())
    {
        Some(s) => s,
        None => {
            let rows: Vec<(String,)> = sqlx::query_as(
                "select distinct o.slug from dd_events e join programs p on p.id = e.program_id
                   join orgs o on o.id = e.org_id where o.active and p.status = 'active' limit 2",
            )
            .fetch_all(&st.pool)
            .await?;
            match rows.as_slice() {
                [(s,)] => s.clone(),
                _ => return Err(ApiErr::not_found()),
            }
        }
    };
    Ok(Redirect::temporary(&format!("/o/{slug}/{page}")).into_response())
}
