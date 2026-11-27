//! WebSocket endpoint `/dd/ws`. Roles: `?o=<slug>` public screen, `?as=admin`
//! coordinator, `?as=juror`, `?as=team` (from their session cookies). On
//! connect the socket gets the full state (`hello`); afterwards only changes.
//! Clients reconnect with backoff and fetch the full state again.

use super::hub::{Aud, Hub, Role};
use super::repo::{self, now_ms};
use super::{resolve_juror, resolve_team};
use app::ssr::auth::AuthCtx;
use app::ssr::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use domain::demoday::api::{WsIn, WsMsg};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::broadcast::error::RecvError;

#[derive(Deserialize)]
pub struct WsQ {
    pub o: Option<String>,
    #[serde(rename = "as")]
    pub role: Option<String>,
}

/// Cross-site WebSocket hijacking guard: a browser Origin must match the Host.
fn same_origin(h: &HeaderMap) -> bool {
    let Some(origin) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let host = h
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    origin.split("://").nth(1).map(|o| o.trim_end_matches('/')) == Some(host)
}

pub async fn handler(
    ws: WebSocketUpgrade,
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    Query(q): Query<WsQ>,
    headers: HeaderMap,
    ctx: Option<Extension<AuthCtx>>,
) -> Response {
    if !same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "origin").into_response();
    }
    let resolved: Result<(i64, Role, bool), StatusCode> = async {
        match q.role.as_deref() {
            Some("admin") => {
                let c = ctx
                    .as_deref()
                    .filter(|c| c.role == "coordinator")
                    .ok_or(StatusCode::UNAUTHORIZED)?;
                let p = c.program_id.ok_or(StatusCode::NOT_FOUND)?;
                let ev = repo::event_for_program(&st.pool, p, c.org_id.unwrap_or(0))
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                    .ok_or(StatusCode::NOT_FOUND)?;
                Ok((ev.id, Role::Admin, true))
            }
            Some("juror") => {
                let j = resolve_juror(&st, &headers).await.map_err(|e| e.0)?;
                Ok((j.ev.id, Role::Juror(j.juror_id), false))
            }
            Some("team") => {
                let t = resolve_team(&st, &headers).await.map_err(|e| e.0)?;
                Ok((t.ev.id, Role::Team(t.team.id), false))
            }
            _ => {
                let slug = q.o.clone().unwrap_or_default();
                let ev = repo::live_event_for_slug(&st.pool, &slug)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                    .ok_or(StatusCode::NOT_FOUND)?;
                let can = super::public::coordinator_of(ctx.as_deref(), ev.org_id);
                Ok((ev.id, Role::Public, can))
            }
        }
    }
    .await;
    match resolved {
        Ok((event, role, can)) => ws
            .on_upgrade(move |socket| run(socket, st, hub, event, role, can))
            .into_response(),
        Err(s) => (s, "").into_response(),
    }
}

async fn run(socket: WebSocket, st: AppState, hub: Hub, event: i64, role: Role, can_control: bool) {
    let (mut tx, mut rx) = socket.split();
    let mut sub = hub.subscribe(event);
    let hello = async {
        let ev = repo::event_by_id(&st.pool, event).await.ok()??;
        let stage = repo::stage(&st.pool, &ev).await.ok()?;
        Some(WsMsg::Hello {
            server_now: now_ms(),
            stage,
            reveal: repo::reveal_public(&ev),
            can_control,
        })
    }
    .await;
    let send = |m: &WsMsg| Message::Text(serde_json::to_string(m).unwrap_or_default().into());
    let Some(hello) = hello else {
        hub.leave(event);
        return;
    };
    if tx.send(send(&hello)).await.is_err() {
        hub.leave(event);
        return;
    }
    match role {
        Role::Juror(j) => {
            let online = hub.juror_presence(event, j, 1);
            hub.send(event, Aud::Admin, &WsMsg::Presence { online });
        }
        Role::Admin => {
            let _ = tx
                .send(send(&WsMsg::Presence {
                    online: hub.online(event),
                }))
                .await;
        }
        _ => {}
    }
    let mut ping = tokio::time::interval(std::time::Duration::from_secs(25));
    ping.tick().await;
    loop {
        tokio::select! {
            m = sub.recv() => match m {
                Ok(out) => {
                    if out.aud.reaches(role) && tx.send(Message::Text(out.text.clone().into())).await.is_err() {
                        break;
                    }
                }
                // too slow: tell the client to fetch everything again
                Err(RecvError::Lagged(_)) => {
                    if tx.send(send(&WsMsg::Config)).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Closed) => break,
            },
            m = rx.next() => match m {
                Some(Ok(Message::Text(t))) => {
                    match serde_json::from_str::<WsIn>(t.as_str()) {
                        Ok(WsIn::Ping) => {
                            if tx.send(send(&WsMsg::Pong { server_now: now_ms() })).await.is_err() {
                                break;
                            }
                        }
                        Ok(WsIn::Progress { team_id, filled }) => {
                            if let Role::Juror(j) = role {
                                let filled = filled.clamp(0, 100);
                                hub.set_progress(event, team_id, j, filled);
                                hub.send(event, Aud::Admin, &WsMsg::Progress { juror_id: j, team_id, filled });
                            }
                        }
                        Err(_) => {}
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
            _ = ping.tick() => {
                if tx.send(Message::Ping(Default::default())).await.is_err() {
                    break;
                }
            }
        }
    }
    hub.leave(event);
    if let Role::Juror(j) = role {
        let online = hub.juror_presence(event, j, -1);
        hub.send(event, Aud::Admin, &WsMsg::Presence { online });
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{header, HeaderMap, HeaderValue};

    #[test]
    fn origin_check() {
        let mut h = HeaderMap::new();
        assert!(super::same_origin(&h));
        h.insert(header::HOST, HeaderValue::from_static("munsif.im"));
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://munsif.im"),
        );
        assert!(super::same_origin(&h));
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.example"),
        );
        assert!(!super::same_origin(&h));
    }
}
