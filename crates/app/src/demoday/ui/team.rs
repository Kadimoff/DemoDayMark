//! Teams: sign-in by link or code (`/t/<code>`, `/t`) and the team page
//! (`/komanda`): deadline countdown, presentation upload, running order,
//! "you're next" notices, own slides while on stage (if allowed).

use super::super::client::{self, Clock, Fail};
use super::super::i18n::tr;
use super::{clock_text, fmt_local, lang, phase_key, view_of, Conn, ErrLine};
use domain::demoday::api::*;
use leptos::prelude::*;
use leptos_meta::{Stylesheet, Title};
use leptos_router::hooks::use_params_map;
use serde_json::json;

#[component]
fn DdHead(title: &'static str) -> impl IntoView {
    let l = lang();
    view! {
        <Title text=format!("{} | munsif.im", tr(l, title)) />
        <Stylesheet id="dd-css" href=format!("/style/demoday.css?v={}", crate::ASSET_VERSION) />
    }
    .into_any()
}

#[component]
pub fn TeamLoginView() -> impl IntoView {
    let l = lang();
    let params = use_params_map();
    let code = RwSignal::new(String::new());
    let err: RwSignal<Option<Fail>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let login = move |c: String| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            match client::post::<serde_json::Value>("/dd/api/t/login", json!({ "code": c })).await {
                Ok(_) => client::go("/komanda"),
                Err(f) => {
                    err.try_set(Some(f));
                    busy.try_set(false);
                }
            }
        });
    };
    // a link with the code signs in at once
    Effect::new(move |_| {
        let c = params.with(|p| p.get("code").unwrap_or_default());
        if !c.is_empty() {
            code.set(c.clone());
            login(c);
        }
    });
    view! {
        <DdHead title="dd.t.login_title" />
        <main class="dd-phone dd-join">
            <img class="dd-join__mark" src="/brand/munsif-mark.svg" alt="" width="40" height="40" />
            <h1>{tr(l, "dd.t.login_title")}</h1>
            <form class="dd-card dd-form" on:submit=move |e: leptos::ev::SubmitEvent| {
                e.prevent_default();
                login(code.get_untracked());
            }>
                <label for="dd-tcode">{tr(l, "dd.t.code")}</label>
                <input id="dd-tcode" class="dd-input dd-mono" autocomplete="one-time-code" placeholder="XXXX-XXXX-XXXX" required
                    prop:value=move || code.get() on:input=move |e| code.set(event_target_value(&e)) />
                <button class="dd-btn dd-btn--primary dd-btn--block" type="submit" disabled=move || busy.get()>{tr(l, "dd.t.enter")}</button>
                <p class="dd-muted dd-small">{tr(l, "dd.t.code_help")}</p>
            </form>
            <ErrLine err />
        </main>
    }
    .into_any()
}

#[component]
pub fn TeamView() -> impl IntoView {
    let l = lang();
    let st: RwSignal<Option<TeamState>> = RwSignal::new(None);
    let err: RwSignal<Option<Fail>> = RwSignal::new(None);
    let unauth = RwSignal::new(false);
    let clock = Clock::new(500);
    let connected = RwSignal::new(false);
    let notice: RwSignal<Option<(String, String)>> = RwSignal::new(None);
    let uploading = RwSignal::new(false);
    let load = move || {
        leptos::task::spawn_local(async move {
            match client::get::<TeamState>("/dd/api/team/state").await {
                Ok(s) => {
                    clock.sync(s.stage.server_now);
                    // "you're next" / "on stage": buzz once when it changes
                    let before = st
                        .with_untracked(|o| o.as_ref().map(|o| (o.queue.ahead, o.queue.on_stage)));
                    let now = (s.queue.ahead, s.queue.on_stage);
                    if before.is_some() && before != Some(now) && (now.0 == Some(0) || now.1) {
                        client::vibrate(400);
                    }
                    st.try_set(Some(s));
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
        load();
        let lv = client::live(
            "as=team".into(),
            move |m| match m {
                WsMsg::Stage { stage } => {
                    clock.sync(stage.server_now);
                    // the queue depends on the stage: fetch it again
                    load();
                }
                WsMsg::Notice { title, body } => {
                    notice.try_set(Some((title, body)));
                    client::vibrate(400);
                    load();
                }
                WsMsg::Config => load(),
                WsMsg::Bye => {
                    unauth.try_set(true);
                }
                WsMsg::Pong { server_now } => clock.sync(server_now),
                _ => {}
            },
            load,
        );
        Effect::new(move |_| connected.set(lv.connected.get()));
    });
    let deadline_left = Memo::new(move |_| {
        let d = st.with(|s| s.as_ref().and_then(|s| s.deadline))?;
        Some(((d - clock.now.get()) / 1000).max(0))
    });
    let on_stage = move || st.with(|s| s.as_ref().map(|s| s.queue.on_stage).unwrap_or(false));
    let v = Memo::new(move |_| {
        st.with(|s| s.as_ref().map(|s| view_of(&s.stage.timer, clock.now.get())))
    });
    view! {
        <DdHead title="dd.t.title" />
        <main class="dd-phone dd-team">
            {move || unauth.get().then(|| view! {
                <div class="dd-card dd-card--warn">
                    <h1>{tr(l, "dd.t.signed_out")}</h1>
                    <p>{tr(l, "dd.t.signed_out_help")}</p>
                    <a class="dd-btn dd-btn--primary" href="/t">{tr(l, "dd.t.enter")}</a>
                </div>
            })}
            <ErrLine err />
            <Show when=move || !unauth.get() && st.with(|s| s.is_some())>
                <header class="dd-jhead">
                    <div>
                        <p class="dd-jhead__event">{move || st.with(|s| s.as_ref().map(|s| s.event_name.clone()).unwrap_or_default())}</p>
                        <h1 class="dd-jhead__me">{move || st.with(|s| s.as_ref().map(|s| s.name.clone()).unwrap_or_default())}</h1>
                    </div>
                    <Conn connected />
                </header>
                {move || notice.get().map(|(t, b)| view! {
                    <div class="dd-banner dd-banner--nudge" role="alert" on:click=move |_| notice.set(None)>
                        <b>{t}</b>
                        <span>{b}</span>
                    </div>
                })}
                // queue: where we are
                {move || st.with(|s| s.as_ref().map(|s| s.queue.clone())).map(|q| {
                    let (cls, text) = if q.on_stage {
                        ("is-stage", tr(l, "dd.t.on_stage").to_string())
                    } else if q.ahead == Some(0) {
                        ("is-next", tr(l, "dd.t.you_next").to_string())
                    } else if let Some(n) = q.ahead {
                        ("", format!("{} {n}", tr(l, "dd.t.ahead")))
                    } else {
                        ("", format!("{} {} / {}", tr(l, "dd.t.position"), q.position, q.total))
                    };
                    view! { <div class=format!("dd-queue {cls}") role="status"><p>{text}</p></div> }
                })}
                {move || on_stage().then(|| view! {
                    <section class="dd-card dd-team-stage">
                        <p class="dd-pult__clock">{move || v.get().map(|v| clock_text(v.remaining)).unwrap_or_default()}</p>
                        <p class="dd-muted">{move || v.get().map(|v| tr(l, phase_key(v.kind))).unwrap_or("")}</p>
                        {move || st.with(|s| s.as_ref().map(|s| s.slide_control).unwrap_or(false)).then(|| view! {
                            <div class="dd-pult__row">
                                <button type="button" class="dd-btn" on:click=move |_| client::act("/dd/api/team/slide", json!({"delta": -1}), err)>{tr(l, "dd.live.slide_prev")}</button>
                                <button type="button" class="dd-btn dd-btn--primary" on:click=move |_| client::act("/dd/api/team/slide", json!({"delta": 1}), err)>{tr(l, "dd.live.slide_next")}</button>
                            </div>
                        })}
                    </section>
                })}
                <section class="dd-card">
                    <h2>{tr(l, "dd.t.presentation")}</h2>
                    {move || deadline_left.get().map(|left| {
                        let d = st.with_untracked(|s| s.as_ref().and_then(|s| s.deadline)).unwrap_or(0);
                        view! {
                            <p class=if left == 0 { "dd-deadline is-over" } else if left < 3600 { "dd-deadline is-soon" } else { "dd-deadline" }>
                                {if left == 0 {
                                    tr(l, "dd.t.deadline_over").to_string()
                                } else {
                                    format!("{} {} ({})", tr(l, "dd.t.deadline_in"), countdown(left), fmt_local(d))
                                }}
                            </p>
                        }
                    })}
                    {move || st.with(|s| s.as_ref().and_then(|s| s.presentation.clone())).map(|p| view! {
                        <p class="dd-file">
                            <a href=p.url.clone() target="_blank" rel="noopener">{p.name.clone()}</a>
                            <span class="dd-muted dd-small">{format!(" {} {}, {}", p.pages.map(|x| x.to_string()).unwrap_or("?".into()), tr(l, "dd.pages"), fmt_local(p.created_at))}</span>
                        </p>
                    })}
                    {move || {
                        let (open, pptx, mb) = st.with(|s| s.as_ref().map(|s| (s.uploads_open, s.pptx, s.max_upload_mb)).unwrap_or((false, false, 50)));
                        if !open {
                            return view! { <p class="dd-muted">{tr(l, "dd.t.uploads_closed")}</p> }.into_any();
                        }
                        view! {
                            <form id="dd-tup" class="dd-form" on:change=move |_| {
                                uploading.set(true);
                                leptos::task::spawn_local(async move {
                                    match client::upload("/dd/api/team/upload", "dd-tup").await {
                                        Ok(_) => { err.try_set(None); load(); }
                                        Err(f) => { err.try_set(Some(f)); }
                                    }
                                    uploading.try_set(false);
                                });
                            }>
                                <label class="dd-btn dd-btn--primary dd-btn--block">
                                    {move || if uploading.get() { tr(l, "dd.t.uploading") } else { tr(l, "dd.t.upload") }}
                                    <input type="file" name="file" hidden accept=if pptx { ".pdf,.pptx,application/pdf" } else { ".pdf,application/pdf" } />
                                </label>
                                <p class="dd-muted dd-small">{format!("{} {} MB.", if pptx { tr(l, "dd.t.formats_pptx") } else { tr(l, "dd.t.formats_pdf") }, mb)}</p>
                            </form>
                        }.into_any()
                    }}
                </section>
                <section class="dd-card">
                    <h2>{tr(l, "dd.t.order")}</h2>
                    <ol class="dd-runorder">
                        {move || {
                            let (order, me, cur) = st.with(|s| s.as_ref().map(|s| (s.order.clone(), s.name.clone(), s.queue.current)).unwrap_or_default());
                            order.into_iter().enumerate().map(|(i, n)| {
                                let cls = format!("{}{}", if n == me { "is-me" } else { "" }, if cur > 0 && i + 1 == cur { " is-stage" } else { "" });
                                view! { <li class=cls>{n}</li> }
                            }).collect_view()
                        }}
                    </ol>
                </section>
                <TeamProfile st err />
                {move || st.with(|s| s.as_ref().map(|s| !s.notices.is_empty()).unwrap_or(false)).then(|| view! {
                    <section class="dd-card">
                        <h2>{tr(l, "dd.t.notices")}</h2>
                        <ul class="dd-notices">
                            {st.with(|s| s.as_ref().map(|s| s.notices.clone()).unwrap_or_default()).into_iter().map(|n| view! {
                                <li><b>{n.title}</b><span>{n.body}</span><span class="dd-muted dd-small">{fmt_local(n.at)}</span></li>
                            }).collect_view()}
                        </ul>
                    </section>
                })}
                <form class="dd-jlogout" on:submit=move |e: leptos::ev::SubmitEvent| {
                    e.prevent_default();
                    leptos::task::spawn_local(async move {
                        let _ = client::post::<serde_json::Value>("/dd/api/team/logout", json!({})).await;
                        client::go("/t");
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
fn TeamProfile(st: RwSignal<Option<TeamState>>, err: RwSignal<Option<Fail>>) -> impl IntoView {
    let l = lang();
    let s0 = st.get_untracked();
    let project = RwSignal::new(s0.as_ref().map(|s| s.project.clone()).unwrap_or_default());
    let members = RwSignal::new(
        s0.as_ref()
            .map(|s| s.members.join("\n"))
            .unwrap_or_default(),
    );
    let site = RwSignal::new(s0.as_ref().map(|s| s.site_url.clone()).unwrap_or_default());
    let saved = RwSignal::new(false);
    view! {
        <details class="dd-card">
            <summary><h2 class="dd-inline">{tr(l, "dd.t.profile")}</h2></summary>
            <form class="dd-form" on:submit=move |e: leptos::ev::SubmitEvent| {
                e.prevent_default();
                let body = json!({
                    "project": project.get_untracked(),
                    "members": members.get_untracked().lines().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>(),
                    "site_url": site.get_untracked(),
                });
                client::act_then("/dd/api/team/profile", body, err, move || saved.set(true));
            }>
                <label class="dd-label" for="dd-tp-project">{tr(l, "dd.team.project")}</label>
                <input id="dd-tp-project" class="dd-input" prop:value=move || project.get() on:input=move |e| project.set(event_target_value(&e)) />
                <label class="dd-label" for="dd-tp-members">{tr(l, "dd.t.members")}</label>
                <textarea id="dd-tp-members" class="dd-input" rows="3" prop:value=move || members.get() on:input=move |e| members.set(event_target_value(&e))></textarea>
                <label class="dd-label" for="dd-tp-site">{tr(l, "dd.t.site")}</label>
                <input id="dd-tp-site" class="dd-input" type="url" placeholder="https://" prop:value=move || site.get() on:input=move |e| site.set(event_target_value(&e)) />
                <button class="dd-btn" type="submit">{tr(l, "dd.save")}</button>
                {move || saved.get().then(|| view! { <span class="dd-ok" role="status">{tr(l, "dd.saved")}</span> })}
            </form>
        </details>
    }
    .into_any()
}

/// "2 gün 03:15:20" style countdown.
fn countdown(sec: i64) -> String {
    let d = sec / 86_400;
    let h = (sec % 86_400) / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if d > 0 {
        format!("{d} gün {h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}
