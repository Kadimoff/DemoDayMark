//! Jurors: QR sign-in (`/j/<code>`, shared `/jp/<code>`) and the phone panel
//! (`/juror`): teams, scoring per criterion, an offline-safe outbox with
//! idempotent op ids, and live stage info.

use super::super::client::{self, Clock, Fail};
use super::super::i18n::tr;
use super::{clock_text, fail_text, lang, phase_key, urgency, view_of, Conn, ErrLine};
use domain::demoday::api::*;
use leptos::prelude::*;
use leptos_meta::{Stylesheet, Title};
use leptos_router::hooks::use_params_map;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[component]
fn DdHead(title: &'static str) -> impl IntoView {
    let l = lang();
    view! {
        <Title text=format!("{} | munsif.im", tr(l, title)) />
        <Stylesheet id="dd-css" href=format!("/style/demoday.css?v={}", crate::ASSET_VERSION) />
    }
    .into_any()
}

/// One-time QR invite or the shared juror QR: the juror types a name and is in.
#[component]
fn Join(shared: bool) -> impl IntoView {
    let l = lang();
    let params = use_params_map();
    let code = move || params.with(|p| p.get("code").unwrap_or_default());
    let info: RwSignal<Option<JoinInfo>> = RwSignal::new(None);
    let name = RwSignal::new(String::new());
    let err: RwSignal<Option<Fail>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let base = if shared { "/dd/api/jp" } else { "/dd/api/j" };
    Effect::new(move |_| {
        let c = code();
        leptos::task::spawn_local(async move {
            match client::get::<JoinInfo>(&format!("{base}/{c}")).await {
                Ok(i) => {
                    info.try_set(Some(i));
                }
                Err(f) => {
                    err.try_set(Some(f));
                }
            }
        });
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let body = serde_json::json!({"code": code(), "name": name.get_untracked()});
        let url = format!("{base}/redeem");
        leptos::task::spawn_local(async move {
            match client::post::<serde_json::Value>(&url, body).await {
                Ok(_) => client::go("/juror"),
                Err(f) => {
                    err.try_set(Some(f));
                    busy.try_set(false);
                }
            }
        });
    };
    view! {
        <DdHead title="dd.j.join_title" />
        <main class="dd-phone dd-join">
            <img class="dd-join__mark" src="/brand/munsif-mark.svg" alt="" width="40" height="40" />
            <h1>{tr(l, "dd.j.join_title")}</h1>
            <p class="dd-muted">{move || info.get().map(|i| i.event_name).unwrap_or_default()}</p>
            {move || match info.get() {
                None => view! { <p class="dd-muted">{tr(l, "dd.loading")}</p> }.into_any(),
                Some(i) if !i.valid => view! {
                    <div class="dd-card dd-card--warn"><p>{tr(l, &i.reason)}</p><p class="dd-muted">{tr(l, "dd.j.ask_new")}</p></div>
                }.into_any(),
                Some(_) => view! {
                    <form class="dd-card dd-form" on:submit=submit>
                        <label for="dd-jname">{tr(l, "dd.j.your_name")}</label>
                        <input id="dd-jname" name="name" autocomplete="name" required minlength="2" maxlength="80"
                            prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e)) />
                        <button class="dd-btn dd-btn--primary dd-btn--block" type="submit" disabled=move || busy.get()>{tr(l, "dd.j.enter")}</button>
                        <p class="dd-muted dd-small">{tr(l, "dd.j.once")}</p>
                    </form>
                }.into_any(),
            }}
            <ErrLine err />
        </main>
    }
    .into_any()
}

#[component]
pub fn JoinView() -> impl IntoView {
    view! { <Join shared=false /> }
}

#[component]
pub fn PickView() -> impl IntoView {
    view! { <Join shared=true /> }
}

/// A score waiting in the phone's outbox (localStorage) until the server confirms it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct OutOp {
    op_id: String,
    team_id: i64,
    values: BTreeMap<String, f64>,
    note: String,
    tags: Vec<String>,
    client_at: i64,
}

#[derive(Clone, Debug, PartialEq, Default)]
struct Draft {
    values: BTreeMap<String, i64>,
    note: String,
    tags: Vec<String>,
}

const OUTBOX: &str = "dd.outbox.v1";

fn load_outbox() -> Vec<OutOp> {
    client::storage_get(OUTBOX)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[derive(Clone, Copy)]
struct J {
    st: RwSignal<Option<JurorState>>,
    sel: RwSignal<Option<i64>>,
    drafts: RwSignal<BTreeMap<i64, Draft>>,
    outbox: RwSignal<Vec<OutOp>>,
    rejected: RwSignal<BTreeMap<i64, String>>,
    saved: RwSignal<Option<i64>>,
    clock: Clock,
}

impl J {
    fn draft(&self, team: i64) -> Draft {
        if let Some(d) = self.drafts.with_untracked(|d| d.get(&team).cloned()) {
            return d;
        }
        self.st
            .with_untracked(|s| {
                s.as_ref().and_then(|s| {
                    s.my_scores
                        .iter()
                        .find(|m| m.team_id == team)
                        .map(|m| Draft {
                            values: m
                                .values
                                .iter()
                                .map(|(k, v)| (k.clone(), *v as i64))
                                .collect(),
                            note: m.note.clone(),
                            tags: m.tags.clone(),
                        })
                })
            })
            .unwrap_or_default()
    }
}

#[component]
pub fn JurorView() -> impl IntoView {
    let l = lang();
    let j = J {
        st: RwSignal::new(None),
        sel: RwSignal::new(None),
        drafts: RwSignal::new(BTreeMap::new()),
        outbox: RwSignal::new(Vec::new()),
        rejected: RwSignal::new(BTreeMap::new()),
        saved: RwSignal::new(None),
        clock: Clock::new(250),
    };
    let unauth = RwSignal::new(false);
    let err: RwSignal<Option<Fail>> = RwSignal::new(None);
    let nudge: RwSignal<Option<i64>> = RwSignal::new(None);
    let offline = RwSignal::new(false);
    let connected = RwSignal::new(false);
    let flushing = StoredValue::new(false);
    let live_sv: StoredValue<Option<client::Live>> = StoredValue::new(None);

    // sends queued ops one by one; a network error keeps them for the next try
    let flush = move || {
        if flushing.get_value() {
            return;
        }
        flushing.set_value(true);
        leptos::task::spawn_local(async move {
            while let Some(op) = j.outbox.with_untracked(|o| o.first().cloned()) {
                let body = serde_json::json!({
                    "team_id": op.team_id, "values": op.values, "note": op.note, "tags": op.tags,
                    "op_id": op.op_id, "client_at": op.client_at,
                });
                match client::post::<ScoreResult>("/dd/api/juror/score", body).await {
                    Ok(r) => {
                        j.outbox.try_update(|o| o.retain(|x| x.op_id != op.op_id));
                        j.rejected.try_update(|m| {
                            m.remove(&r.team_id);
                        });
                        j.st.try_update(|s| {
                            if let Some(s) = s {
                                s.my_scores.retain(|m| m.team_id != r.team_id);
                                s.my_scores.push(MyScore {
                                    team_id: r.team_id,
                                    values: r.values.clone(),
                                    note: r.note.clone(),
                                    tags: r.tags.clone(),
                                    updated_at: r.updated_at,
                                    total: r.total,
                                });
                            }
                        });
                        j.drafts.try_update(|d| {
                            d.remove(&r.team_id);
                        });
                        j.saved.try_set(Some(r.team_id));
                        offline.try_set(false);
                    }
                    Err(f) if f.status == 401 => {
                        unauth.try_set(true);
                        break;
                    }
                    Err(f) if f.status == 0 || f.status >= 500 => {
                        // kept in the outbox: retried every 5 s and on reconnect
                        offline.try_set(true);
                        break;
                    }
                    Err(f) => {
                        // refused by the server (closed, invalid): kept there with its values
                        j.outbox.try_update(|o| o.retain(|x| x.op_id != op.op_id));
                        j.rejected.try_update(|m| {
                            m.insert(op.team_id, fail_text(l, &f));
                        });
                    }
                }
                client::storage_set(
                    OUTBOX,
                    &serde_json::to_string(&j.outbox.get_untracked()).unwrap_or_default(),
                );
            }
            client::storage_set(
                OUTBOX,
                &serde_json::to_string(&j.outbox.get_untracked()).unwrap_or_default(),
            );
            flushing.set_value(false);
        });
    };

    let load = move || {
        leptos::task::spawn_local(async move {
            match client::get::<JurorState>("/dd/api/juror/state").await {
                Ok(s) => {
                    j.clock.sync(s.stage.server_now);
                    if j.sel.get_untracked().is_none() {
                        let first = s
                            .stage
                            .team
                            .as_ref()
                            .map(|t| t.id)
                            .or(s.teams.first().map(|t| t.id));
                        j.sel.try_set(first);
                    }
                    j.st.try_set(Some(s));
                    err.try_set(None);
                    flush();
                }
                Err(f) if f.status == 401 => {
                    unauth.try_set(true);
                }
                Err(f) => {
                    err.try_set(Some(f));
                }
            }
        });
    };

    Effect::new(move |_| {
        j.outbox.set(load_outbox());
        let lv = client::live(
            "as=juror".into(),
            move |m| match m {
                WsMsg::Hello {
                    server_now, stage, ..
                } => {
                    j.clock.sync(server_now);
                    j.st.try_update(|s| {
                        if let Some(s) = s {
                            s.stage = stage;
                        }
                    });
                }
                WsMsg::Stage { stage } => {
                    j.clock.sync(stage.server_now);
                    let new_team = stage.team.as_ref().map(|t| t.id);
                    let old_team = j.st.with_untracked(|s| {
                        s.as_ref().and_then(|s| s.stage.team.as_ref().map(|t| t.id))
                    });
                    j.st.try_update(|s| {
                        if let Some(s) = s {
                            s.stage = stage;
                        }
                    });
                    // follow the stage unless the juror is in the middle of another team's draft
                    if new_team.is_some() && new_team != old_team {
                        let cur = j.sel.get_untracked();
                        let busy = cur
                            .map(|c| j.drafts.with_untracked(|d| d.contains_key(&c)))
                            .unwrap_or(false);
                        if !busy {
                            j.sel.try_set(new_team);
                        }
                    }
                }
                WsMsg::Locked { locked } => {
                    j.st.try_update(|s| {
                        if let Some(s) = s {
                            s.locked = locked;
                        }
                    });
                }
                WsMsg::Config => load(),
                WsMsg::Nudge { team_id } => {
                    nudge.try_set(Some(team_id));
                    client::vibrate(300);
                }
                WsMsg::Bye => {
                    unauth.try_set(true);
                }
                WsMsg::Pong { server_now } => j.clock.sync(server_now),
                _ => {}
            },
            load,
        );
        live_sv.set_value(Some(lv));
        Effect::new(move |_| connected.set(lv.connected.get()));
        // the outbox is retried every 5 s while anything waits in it
        #[cfg(feature = "hydrate")]
        if let Ok(h) = set_interval_with_handle(
            move || {
                if !j.outbox.with_untracked(|o| o.is_empty()) {
                    flush();
                }
            },
            std::time::Duration::from_secs(5),
        ) {
            on_cleanup(move || h.clear());
        }
    });

    let send_progress = move |team: i64, filled: i64| {
        if let Some(lv) = live_sv.get_value() {
            lv.send(&WsIn::Progress {
                team_id: team,
                filled,
            });
        }
    };

    view! {
        <DdHead title="dd.j.title" />
        <main class="dd-phone dd-juror">
            {move || unauth.get().then(|| view! {
                <div class="dd-card dd-card--warn"><h1>{tr(l, "dd.j.signed_out")}</h1><p>{tr(l, "dd.j.scan_again")}</p></div>
            })}
            <ErrLine err />
            {move || (!unauth.get() && j.st.with(|s| s.is_none())).then(|| view! { <p class="dd-muted">{tr(l, "dd.loading")}</p> })}
            <Show when=move || !unauth.get() && j.st.with(|s| s.is_some())>
                <header class="dd-jhead">
                    <div>
                        <p class="dd-jhead__event">{move || j.st.with(|s| s.as_ref().map(|s| s.stage.event_name.clone()).unwrap_or_default())}</p>
                        <p class="dd-jhead__me">{move || j.st.with(|s| s.as_ref().map(|s| s.me_name.clone()).unwrap_or_default())}</p>
                    </div>
                    <Conn connected />
                </header>
                <StageStrip j />
                {move || {
                    let n = j.outbox.with(|o| o.len());
                    (n > 0).then(|| {
                        let text = if offline.get() {
                            format!("{} ({n})", tr(l, "dd.j.queued"))
                        } else {
                            tr(l, "dd.j.sending").to_string()
                        };
                        view! { <p class="dd-banner dd-banner--queue" role="status">{text}</p> }
                    })
                }}
                {move || j.st.with(|s| s.as_ref().map(|s| s.locked).unwrap_or(false)).then(|| view! {
                    <p class="dd-banner dd-banner--lock" role="status">{tr(l, "dd.j.locked")}</p>
                })}
                {move || nudge.get().map(|_| view! {
                    <p class="dd-banner dd-banner--nudge" role="alert" on:click=move |_| nudge.set(None)>{tr(l, "dd.j.nudge")}</p>
                })}
                <TeamChips j />
                <ScoreForm j flush send_progress />
                <form class="dd-jlogout" on:submit=move |e: leptos::ev::SubmitEvent| {
                    e.prevent_default();
                    leptos::task::spawn_local(async move {
                        let _ = client::post::<serde_json::Value>("/dd/api/juror/logout", serde_json::json!({})).await;
                        client::reload();
                    });
                }>
                    <button type="submit" class="dd-link">{tr(l, "dd.j.logout")}</button>
                </form>
            </Show>
        </main>
    }
    .into_any()
}

#[component]
fn StageStrip(j: J) -> impl IntoView {
    let l = lang();
    let v = Memo::new(move |_| {
        j.st.with(|s| {
            s.as_ref()
                .map(|s| view_of(&s.stage.timer, j.clock.now.get()))
        })
    });
    move || {
        let team = j.st.with(|s| s.as_ref().and_then(|s| s.stage.team.clone()));
        team.map(|t| {
            let id = t.id;
            view! {
                <button type="button" class="dd-strip" on:click=move |_| j.sel.set(Some(id))>
                    <span class="dd-strip__label">{tr(l, "dd.j.on_stage")}</span>
                    <span class="dd-strip__name">{t.name.clone()}</span>
                    <span class=move || format!("dd-strip__clock {}", v.get().map(|v| urgency(&v)).unwrap_or(""))>
                        {move || v.get().map(|v| format!("{} {}", tr(l, phase_key(v.kind)), clock_text(v.remaining))).unwrap_or_default()}
                    </span>
                </button>
            }
        })
    }
}

#[component]
fn TeamChips(j: J) -> impl IntoView {
    let l = lang();
    let teams = Memo::new(move |_| {
        j.st.with(|s| s.as_ref().map(|s| s.teams.clone()).unwrap_or_default())
    });
    view! {
        <nav class="dd-chips" aria-label=tr(l, "dd.j.teams")>
            <For each=move || teams.get() key=|t| t.id let:t>
                {
                    let id = t.id;
                    let state = move || {
                        let sent = j.st.with(|s| s.as_ref().map(|s| s.my_scores.iter().any(|m| m.team_id == id)).unwrap_or(false));
                        let draft = j.drafts.with(|d| d.contains_key(&id));
                        let stage = j.st.with(|s| s.as_ref().and_then(|s| s.stage.team.as_ref().map(|t| t.id)) == Some(id));
                        format!(
                            "dd-chip{}{}{}{}",
                            if j.sel.get() == Some(id) { " is-sel" } else { "" },
                            if sent { " is-sent" } else { "" },
                            if draft { " is-draft" } else { "" },
                            if stage { " is-stage" } else { "" }
                        )
                    };
                    view! {
                        <button type="button" class=state aria-pressed=move || (j.sel.get() == Some(id)).to_string() on:click=move |_| j.sel.set(Some(id))>
                            <span class="dd-chip__dot"></span>
                            {t.name.clone()}
                        </button>
                    }
                }
            </For>
        </nav>
    }
    .into_any()
}

#[component]
fn ScoreForm<F, P>(j: J, flush: F, send_progress: P) -> impl IntoView
where
    F: Fn() + Copy + Send + Sync + 'static,
    P: Fn(i64, i64) + Copy + Send + Sync + 'static,
{
    let l = lang();
    let crit = Memo::new(move |_| {
        j.st.with(|s| s.as_ref().map(|s| s.criteria.clone()).unwrap_or_default())
    });
    let team = Memo::new(move |_| {
        let id = j.sel.get()?;
        j.st.with(|s| {
            s.as_ref()
                .and_then(|s| s.teams.iter().find(|t| t.id == id).cloned())
        })
    });
    let cur = Memo::new(move |_| {
        let id = j.sel.get()?;
        j.drafts.track();
        j.st.track();
        Some(j.draft(id))
    });
    let set_draft = move |f: &dyn Fn(&mut Draft)| {
        let Some(id) = j.sel.get_untracked() else {
            return;
        };
        let mut d = j.draft(id);
        f(&mut d);
        let filled = d.values.len() as i64;
        j.drafts.update(|m| {
            m.insert(id, d);
        });
        j.saved.set(None);
        send_progress(id, filled);
    };
    let locked = move || j.st.with(|s| s.as_ref().map(|s| s.locked).unwrap_or(false));
    let complete = move || {
        let c = crit.get();
        cur.get()
            .map(|d| !c.is_empty() && c.iter().all(|k| d.values.contains_key(&k.key)))
            .unwrap_or(false)
    };
    let sent = move || {
        let id = j.sel.get();
        j.st.with(|s| {
            s.as_ref()
                .map(|s| s.my_scores.iter().any(|m| Some(m.team_id) == id))
                .unwrap_or(false)
        })
    };
    let submit = move |_| {
        let Some(id) = j.sel.get_untracked() else {
            return;
        };
        let d = j.draft(id);
        let op = OutOp {
            op_id: client::op_id(),
            team_id: id,
            values: d
                .values
                .iter()
                .map(|(k, v)| (k.clone(), *v as f64))
                .collect(),
            note: d.note.clone(),
            tags: d.tags.clone(),
            client_at: client::client_now() as i64,
        };
        j.outbox.update(|o| {
            o.retain(|x| x.team_id != id);
            o.push(op);
        });
        client::storage_set(
            OUTBOX,
            &serde_json::to_string(&j.outbox.get_untracked()).unwrap_or_default(),
        );
        flush();
    };
    move || {
        let Some(t) = team.get() else {
            return view! { <p class="dd-muted">{tr(l, "dd.j.pick_team")}</p> }.into_any();
        };
        let (incl, emax, mats, tags) = j.st.with_untracked(|s| {
            s.as_ref()
                .map(|s| {
                    (
                        s.include_entry,
                        s.entry_max,
                        s.materials
                            .as_ref()
                            .and_then(|m| m.iter().find(|x| x.team_id == t.id).cloned()),
                        s.feedback_tags.clone(),
                    )
                })
                .unwrap_or((false, 0.0, None, vec![]))
        });
        let tid = t.id;
        view! {
            <section class="dd-card dd-score" aria-labelledby="dd-score-team">
                <header class="dd-score__head">
                    <h2 id="dd-score-team">{t.name.clone()}</h2>
                    <p class="dd-muted">{t.project.clone()}</p>
                    {(incl && t.entry_score.is_some()).then(|| view! {
                        <p class="dd-score__entry">{format!("{}: {} / {}", tr(l, "dd.entry"), super::fmt2(t.entry_score), emax)}</p>
                    })}
                    {mats.map(|m| view! {
                        <p class="dd-score__links">
                            {m.pres_url.map(|u| view! { <a href=u target="_blank" rel="noopener">{tr(l, "dd.j.presentation")}</a> })}
                            {(!m.site_url.is_empty()).then(|| view! { <a href=m.site_url.clone() target="_blank" rel="noopener noreferrer">{tr(l, "dd.j.site")}</a> })}
                        </p>
                    })}
                </header>
                <For each=move || crit.get() key=|c| c.id let:c>
                    {
                        let key = c.key.clone();
                        let max = c.max_score;
                        let k2 = key.clone();
                        let val = Signal::derive(move || cur.get().and_then(|d| d.values.get(&k2).copied()));
                        view! {
                            <fieldset class="dd-crit">
                                <legend>
                                    <span class="dd-crit__name">{c.name.clone()}</span>
                                    <span class="dd-crit__max">{format!("1-{max}")}</span>
                                </legend>
                                {(!c.description.is_empty()).then(|| view! { <details class="dd-crit__desc"><summary>{tr(l, "dd.j.what")}</summary><p>{c.description.clone()}</p></details> })}
                                <div class=format!("dd-seg dd-seg--{}", if max > 5 { "wide" } else { "narrow" }) role="radiogroup" aria-label=c.name.clone()>
                                    {(1..=max).map(|v| {
                                        let key = key.clone();
                                        view! {
                                            <button
                                                type="button"
                                                role="radio"
                                                class=move || if val.get() == Some(v) { "dd-seg__b is-on" } else { "dd-seg__b" }
                                                aria-checked=move || (val.get() == Some(v)).to_string()
                                                disabled=locked
                                                on:click=move |_| {
                                                    let k = key.clone();
                                                    set_draft(&move |d: &mut Draft| {
                                                        d.values.insert(k.clone(), v);
                                                    });
                                                }
                                            >
                                                {v}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </fieldset>
                        }
                    }
                </For>
                {(!tags.is_empty()).then(|| view! {
                    <div class="dd-tags" aria-label=tr(l, "dd.j.tags")>
                        {tags.into_iter().map(|tag| {
                            let t1 = tag.clone();
                            let t2 = tag.clone();
                            let on = Signal::derive(move || cur.get().map(|d| d.tags.contains(&t1)).unwrap_or(false));
                            view! {
                                <button type="button" class=move || if on.get() { "dd-tag is-on" } else { "dd-tag" } aria-pressed=move || on.get().to_string() disabled=locked
                                    on:click=move |_| {
                                        let t = t2.clone();
                                        set_draft(&move |d: &mut Draft| {
                                            if let Some(i) = d.tags.iter().position(|x| *x == t) {
                                                d.tags.remove(i);
                                            } else {
                                                d.tags.push(t.clone());
                                            }
                                        });
                                    }>
                                    {tag.clone()}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                })}
                <label class="dd-label" for="dd-note">{tr(l, "dd.j.note")}</label>
                <textarea id="dd-note" class="dd-input" rows="2" maxlength="2000" disabled=locked
                    prop:value=move || cur.get().map(|d| d.note).unwrap_or_default()
                    on:change=move |e| {
                        let v = event_target_value(&e);
                        set_draft(&move |d: &mut Draft| d.note = v.clone());
                    }></textarea>
                <div class="dd-score__foot">
                    <span class="dd-muted" role="status">
                        {move || {
                            let filled = cur.get().map(|d| d.values.len()).unwrap_or(0);
                            format!("{filled} / {} {}", crit.get().len(), tr(l, "dd.j.criteria"))
                        }}
                    </span>
                    <button type="button" class="dd-btn dd-btn--primary" disabled=move || locked() || !complete() on:click=submit>
                        {move || if sent() { tr(l, "dd.j.update") } else { tr(l, "dd.j.send") }}
                    </button>
                </div>
                {move || (j.saved.get() == Some(tid)).then(|| view! { <p class="dd-ok" role="status">{tr(l, "dd.j.saved")}</p> })}
                {move || j.rejected.with(|m| m.get(&tid).cloned()).map(|m| view! { <p class="dd-err" role="alert">{m}</p> })}
            </section>
        }.into_any()
    }
}
