//! Coordinator pages: setup (`/demoday`), live panel (`/demoday/live`),
//! phone remote (`/demoday/pult`), printable QR sheet (`/demoday/qr`) and
//! score history (`/demoday/history`).

use super::super::client::{self, Clock, Fail};
use super::super::i18n::tr;
use super::{
    clock_text, fail_text, fmt2, fmt_local, lang, phase_key, urgency, view_of, Conn, ErrLine, Ring,
};
use crate::ui::AppFrame;
use domain::demoday::api::*;
use domain::demoday::timer::Phase;
use leptos::prelude::*;
use leptos_meta::{Stylesheet, Title};
use serde_json::json;

#[derive(Clone, Copy)]
pub struct Adm {
    pub st: RwSignal<Option<AdminState>>,
    pub err: RwSignal<Option<Fail>>,
    pub gate: RwSignal<Option<Fail>>,
    pub clock: Clock,
    pub connected: RwSignal<bool>,
    pub progress: RwSignal<Vec<(i64, i64, i64)>>,
    pub online: RwSignal<Vec<i64>>,
}

impl Adm {
    pub fn reload(self) {
        leptos::task::spawn_local(async move {
            match client::get::<AdminState>("/dd/api/admin/state").await {
                Ok(s) => {
                    self.clock.sync(s.stage.server_now);
                    self.progress.try_set(s.progress.clone());
                    self.online
                        .try_set(s.jurors.iter().filter(|j| j.online).map(|j| j.id).collect());
                    self.st.try_set(Some(s));
                    self.gate.try_set(None);
                }
                Err(f)
                    if f.status == 401
                        || f.status == 403
                        || f.key == "dd.err.not_enabled"
                        || f.status == 404 =>
                {
                    self.gate.try_set(Some(f));
                }
                Err(f) => {
                    self.err.try_set(Some(f));
                }
            }
        });
    }
    /// POST, then fetch the state again; errors show under the page title.
    pub fn post(self, url: &'static str, body: serde_json::Value) {
        client::act_then(url, body, self.err, move || self.reload());
    }
    /// POST that changes only the stage (the WebSocket brings the new state).
    pub fn stage(self, url: &'static str, body: serde_json::Value) {
        client::act(url, body, self.err);
    }
    pub fn ro(self) -> bool {
        self.st
            .with(|s| s.as_ref().map(|s| s.archived).unwrap_or(true))
    }
}

pub fn use_admin(tick_ms: u64, live: bool) -> Adm {
    let a = Adm {
        st: RwSignal::new(None),
        err: RwSignal::new(None),
        gate: RwSignal::new(None),
        clock: Clock::new(tick_ms),
        connected: RwSignal::new(false),
        progress: RwSignal::new(Vec::new()),
        online: RwSignal::new(Vec::new()),
    };
    Effect::new(move |_| {
        a.reload();
        if !live {
            return;
        }
        let lv = client::live(
            "as=admin".into(),
            move |m| match m {
                WsMsg::Hello {
                    server_now, stage, ..
                } => {
                    a.clock.sync(server_now);
                    a.st.try_update(|s| {
                        if let Some(s) = s {
                            s.stage = stage;
                        }
                    });
                }
                WsMsg::Stage { stage } => {
                    a.clock.sync(stage.server_now);
                    a.st.try_update(|s| {
                        if let Some(s) = s {
                            s.stage = stage;
                        }
                    });
                }
                WsMsg::Results | WsMsg::Config | WsMsg::Reveal { .. } | WsMsg::Notice { .. } => {
                    a.reload()
                }
                WsMsg::Locked { locked } => {
                    a.st.try_update(|s| {
                        if let Some(s) = s {
                            s.locked = locked;
                        }
                    });
                }
                WsMsg::Progress {
                    juror_id,
                    team_id,
                    filled,
                } => {
                    a.progress.try_update(|p| {
                        p.retain(|x| !(x.0 == juror_id && x.1 == team_id));
                        p.push((juror_id, team_id, filled));
                    });
                }
                WsMsg::Presence { online } => {
                    a.online.try_set(online);
                }
                WsMsg::Pong { server_now } => a.clock.sync(server_now),
                _ => {}
            },
            move || a.reload(),
        );
        Effect::new(move |_| a.connected.set(lv.connected.get()));
    });
    a
}

#[component]
fn DdCss() -> impl IntoView {
    view! { <Stylesheet id="dd-css" href=format!("/style/demoday.css?v={}", crate::ASSET_VERSION) /> }
}

/// Sign-in / enable gate shared by the coordinator pages.
#[component]
fn Gate(a: Adm) -> impl IntoView {
    let l = lang();
    let name = RwSignal::new(String::new());
    move || {
        a.gate.get().map(|f| {
            if f.status == 401 || f.status == 403 {
                view! {
                    <div class="card dd-gate">
                        <h2>{tr(l, "dd.gate.login")}</h2>
                        <p class="muted">{tr(l, "dd.gate.login_sub")}</p>
                        <a class="btn" href="/login">{crate::i18n::t(l, "nav.login")}</a>
                    </div>
                }.into_any()
            } else if f.key == "dd.err.not_enabled" {
                view! {
                    <form class="card dd-gate" on:submit=move |e: leptos::ev::SubmitEvent| {
                        e.prevent_default();
                        let n = name.get_untracked();
                        a.post("/dd/api/admin/enable", json!({"name": if n.trim().is_empty() { None } else { Some(n) }}));
                    }>
                        <h2>{tr(l, "dd.gate.enable")}</h2>
                        <p class="muted">{tr(l, "dd.gate.enable_sub")}</p>
                        <label class="dd-label" for="dd-ename">{tr(l, "dd.set.name")}</label>
                        <input id="dd-ename" class="dd-input" placeholder="DemoDay" prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e)) />
                        <button class="btn" type="submit">{tr(l, "dd.gate.enable_btn")}</button>
                    </form>
                }.into_any()
            } else {
                view! { <div class="card dd-gate"><p>{fail_text(l, &f)}</p></div> }.into_any()
            }
        })
    }
}

#[component]
fn SubNav(active: &'static str) -> impl IntoView {
    let l = lang();
    let items = [
        ("/demoday", "dd.nav.setup"),
        ("/demoday/live", "dd.nav.live"),
        ("/demoday/history", "dd.nav.history"),
        ("/demoday/qr", "dd.nav.qr"),
        ("/demoday/pult", "dd.nav.pult"),
    ];
    view! {
        <nav class="dd-subnav" aria-label="DemoDay">
            {items.into_iter().map(|(href, key)| view! {
                <a href=href class=if href == active { "is-on" } else { "" } aria-current=if href == active { Some("page") } else { None }>{tr(l, key)}</a>
            }).collect_view()}
        </nav>
    }
    .into_any()
}

#[component]
fn Head(a: Adm, title: &'static str, active: &'static str) -> impl IntoView {
    let l = lang();
    view! {
        <Title text=format!("{} | munsif.im", tr(l, title)) />
        <DdCss />
        <div class="pagehead dd-pagehead">
            <div>
                <h1>{tr(l, title)}</h1>
                <p class="muted">
                    {move || a.st.with(|s| s.as_ref().map(|s| format!("{} {}", s.program_name, if s.archived { tr(l, "dd.archived") } else { "" })).unwrap_or_default())}
                </p>
            </div>
            <SubNav active />
        </div>
        <ErrLine err=a.err />
        <Gate a />
    }
    .into_any()
}

// ---------------- setup ----------------

#[component]
pub fn SetupView() -> impl IntoView {
    let a = use_admin(1000, false);
    let tab = RwSignal::new("settings");
    let l = lang();
    let tabs = [
        ("settings", "dd.tab.settings"),
        ("criteria", "dd.tab.criteria"),
        ("teams", "dd.tab.teams"),
        ("jurors", "dd.tab.jurors"),
        ("screens", "dd.tab.screens"),
    ];
    view! {
        <AppFrame>
            <Head a title="dd.title.setup" active="/demoday" />
            <Show when=move || a.st.with(|s| s.is_some())>
                {move || a.ro().then(|| view! { <p class="dd-banner dd-banner--lock">{tr(l, "dd.ro")}</p> })}
                <div class="dd-tabs" role="tablist">
                    {tabs.into_iter().map(|(k, key)| view! {
                        <button type="button" role="tab" class=move || if tab.get() == k { "dd-tab is-on" } else { "dd-tab" }
                            aria-selected=move || (tab.get() == k).to_string() on:click=move |_| tab.set(k)>{tr(l, key)}</button>
                    }).collect_view()}
                </div>
                {move || match tab.get() {
                    "criteria" => view! { <CriteriaTab a /> }.into_any(),
                    "teams" => view! { <TeamsTab a /> }.into_any(),
                    "jurors" => view! { <JurorsTab a /> }.into_any(),
                    "screens" => view! { <ScreensTab a /> }.into_any(),
                    _ => view! { <SettingsTab a /> }.into_any(),
                }}
            </Show>
        </AppFrame>
    }
    .into_any()
}

fn num(s: &str) -> Option<i64> {
    s.trim().parse().ok()
}

fn fnum(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse().ok()
}

#[component]
fn SettingsTab(a: Adm) -> impl IntoView {
    let l = lang();
    let s0 = a.st.get_untracked().map(|s| s.settings).unwrap_or_default();
    let name = RwSignal::new(s0.name.clone());
    let date = RwSignal::new(s0.date.clone());
    let pitch =
        RwSignal::new((s0.pitch_sec / 60).to_string() + ":" + &format!("{:02}", s0.pitch_sec % 60));
    let qa = RwSignal::new((s0.qa_sec / 60).to_string() + ":" + &format!("{:02}", s0.qa_sec % 60));
    let incl = RwSignal::new(s0.include_entry);
    let emax = RwSignal::new(s0.entry_max.to_string());
    let show_total = RwSignal::new(s0.show_juror_total);
    let min_j = RwSignal::new(s0.min_jurors_for_rank.to_string());
    let tags = RwSignal::new(s0.feedback_tags.join("\n"));
    let mats = RwSignal::new(s0.jurors_see_materials);
    let last5 = RwSignal::new(s0.last5);
    let sound = RwSignal::new(s0.sound);
    let team_slides = RwSignal::new(s0.team_slides);
    let top = RwSignal::new(s0.reveal_top.to_string());
    let batch = RwSignal::new(s0.reveal_batch.to_string());
    let hide = RwSignal::new(s0.reveal_hide_scores);
    let deadline = RwSignal::new(s0.upload_deadline.map(fmt_input_dt).unwrap_or_default());
    let saved = RwSignal::new(false);
    let mmss = |s: &str| -> Option<i64> {
        let s = s.trim();
        match s.split_once(':') {
            Some((m, ss)) => {
                Some(m.trim().parse::<i64>().ok()? * 60 + ss.trim().parse::<i64>().ok()?)
            }
            None => s.parse::<i64>().ok().map(|m| m * 60),
        }
    };
    let save = move |e: leptos::ev::SubmitEvent| {
        e.prevent_default();
        let body = json!({
            "name": name.get_untracked(), "date": date.get_untracked(),
            "pitch_sec": mmss(&pitch.get_untracked()), "qa_sec": mmss(&qa.get_untracked()),
            "include_entry": incl.get_untracked(), "entry_max": fnum(&emax.get_untracked()),
            "show_juror_total": show_total.get_untracked(), "min_jurors_for_rank": num(&min_j.get_untracked()),
            "feedback_tags": tags.get_untracked().lines().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>(),
            "jurors_see_materials": mats.get_untracked(), "last5": last5.get_untracked(), "sound": sound.get_untracked(),
            "team_slides": team_slides.get_untracked(), "reveal_top": num(&top.get_untracked()),
            "reveal_batch": num(&batch.get_untracked()), "reveal_hide_scores": hide.get_untracked(),
            "upload_deadline": parse_input_dt(&deadline.get_untracked()),
        });
        client::act_then("/dd/api/admin/settings", body, a.err, move || {
            saved.set(true);
            a.reload();
        });
    };
    let check = move |sig: RwSignal<bool>, key: &'static str| {
        view! {
            <label class="dd-check"><input type="checkbox" prop:checked=move || sig.get() on:change=move |e| sig.set(event_target_checked(&e)) />{tr(l, key)}</label>
        }
    };
    let field = move |id: &'static str,
                      key: &'static str,
                      sig: RwSignal<String>,
                      kind: &'static str| {
        view! {
            <div class="dd-field">
                <label class="dd-label" for=id>{tr(l, key)}</label>
                <input id=id class="dd-input" type=kind prop:value=move || sig.get() on:input=move |e| { sig.set(event_target_value(&e)); saved.set(false); } />
            </div>
        }
    };
    view! {
        <form class="card dd-settings" on:submit=save>
            <fieldset disabled=move || a.ro()>
                <div class="dd-grid2">
                    {field("dd-s-name", "dd.set.name", name, "text")}
                    {field("dd-s-date", "dd.set.date", date, "text")}
                    {field("dd-s-pitch", "dd.set.pitch", pitch, "text")}
                    {field("dd-s-qa", "dd.set.qa", qa, "text")}
                    {field("dd-s-emax", "dd.set.entry_max", emax, "text")}
                    {field("dd-s-minj", "dd.set.min_jurors", min_j, "number")}
                    {field("dd-s-top", "dd.set.reveal_top", top, "number")}
                    {field("dd-s-batch", "dd.set.reveal_batch", batch, "number")}
                    {field("dd-s-dl", "dd.set.deadline", deadline, "datetime-local")}
                </div>
                <div class="dd-checks">
                    {check(incl, "dd.set.include_entry")}
                    {check(show_total, "dd.set.show_total")}
                    {check(mats, "dd.set.materials")}
                    {check(last5, "dd.set.last5")}
                    {check(sound, "dd.set.sound")}
                    {check(team_slides, "dd.set.team_slides")}
                    {check(hide, "dd.set.hide_scores")}
                </div>
                <label class="dd-label" for="dd-s-tags">{tr(l, "dd.set.tags")}</label>
                <textarea id="dd-s-tags" class="dd-input" rows="4" prop:value=move || tags.get() on:input=move |e| tags.set(event_target_value(&e))></textarea>
                <p class="muted dd-small">{tr(l, "dd.set.scoring_note")}</p>
                <div class="dd-row">
                    <button class="btn" type="submit">{tr(l, "dd.save")}</button>
                    {move || saved.get().then(|| view! { <span class="dd-ok" role="status">{tr(l, "dd.saved")}</span> })}
                </div>
            </fieldset>
        </form>
    }
    .into_any()
}

/// `datetime-local` value in the browser's zone.
fn fmt_input_dt(ms: i64) -> String {
    #[cfg(feature = "hydrate")]
    {
        let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64));
        format!(
            "{}-{:02}-{:02}T{:02}:{:02}",
            d.get_full_year(),
            d.get_month() + 1,
            d.get_date(),
            d.get_hours(),
            d.get_minutes()
        )
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = ms;
        String::new()
    }
}

fn parse_input_dt(s: &str) -> Option<i64> {
    if s.trim().is_empty() {
        return None;
    }
    #[cfg(feature = "hydrate")]
    {
        let v = js_sys::Date::parse(s);
        (!v.is_nan()).then_some(v as i64)
    }
    #[cfg(not(feature = "hydrate"))]
    None
}

#[component]
fn CriteriaTab(a: Adm) -> impl IntoView {
    let l = lang();
    let crit = Memo::new(move |_| {
        a.st.with(|s| s.as_ref().map(|s| s.criteria.clone()).unwrap_or_default())
    });
    let edit: RwSignal<Option<i64>> = RwSignal::new(None);
    let name = RwSignal::new(String::new());
    let desc = RwSignal::new(String::new());
    let max = RwSignal::new("10".to_string());
    let total = move || crit.get().iter().map(|c| c.max_score).sum::<i64>();
    let start = move |c: Option<domain::demoday::scoring::Criterion>| {
        edit.set(Some(c.as_ref().map(|c| c.id).unwrap_or(0)));
        name.set(c.as_ref().map(|c| c.name.clone()).unwrap_or_default());
        desc.set(
            c.as_ref()
                .map(|c| c.description.clone())
                .unwrap_or_default(),
        );
        max.set(c.as_ref().map(|c| c.max_score).unwrap_or(10).to_string());
    };
    view! {
        <section class="card">
            <div class="dd-row dd-row--between">
                <h2>{tr(l, "dd.tab.criteria")}</h2>
                <span class="muted">{move || format!("{}: {}", tr(l, "dd.crit.sum"), total())}</span>
            </div>
            <table class="dd-table">
                <thead><tr><th>{tr(l, "dd.crit.name")}</th><th class="num">{tr(l, "dd.crit.max")}</th><th></th></tr></thead>
                <tbody>
                    <For each=move || crit.get() key=|c| (c.id, c.name.clone(), c.max_score, c.order_index) let:c>
                        {
                            let id = c.id;
                            let c2 = c.clone();
                            view! {
                                <tr>
                                    <td><b>{c.name.clone()}</b><br /><span class="muted dd-small">{c.description.clone()}</span></td>
                                    <td class="num">{c.max_score}</td>
                                    <td class="dd-actions">
                                        <button type="button" class="dd-icon-btn" aria-label=tr(l, "dd.up") disabled=move || a.ro() on:click=move |_| a.post("/dd/api/admin/criteria/move", json!({"id": id, "dir": -1}))>"↑"</button>
                                        <button type="button" class="dd-icon-btn" aria-label=tr(l, "dd.down") disabled=move || a.ro() on:click=move |_| a.post("/dd/api/admin/criteria/move", json!({"id": id, "dir": 1}))>"↓"</button>
                                        <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| start(Some(c2.clone()))>{tr(l, "dd.edit")}</button>
                                        <button type="button" class="dd-link dd-danger" disabled=move || a.ro() on:click=move |_| {
                                            if confirm(tr(l, "dd.crit.confirm_delete")) {
                                                a.post("/dd/api/admin/criteria/delete", json!({"id": id}));
                                            }
                                        }>{tr(l, "dd.delete")}</button>
                                    </td>
                                </tr>
                            }
                        }
                    </For>
                </tbody>
            </table>
            {move || match edit.get() {
                None => view! { <button type="button" class="btn btn--secondary btn--sm" disabled=move || a.ro() on:click=move |_| start(None)>{tr(l, "dd.crit.add")}</button> }.into_any(),
                Some(id) => view! {
                    <form class="dd-inline-form" on:submit=move |e: leptos::ev::SubmitEvent| {
                        e.prevent_default();
                        let body = json!({"id": if id > 0 { Some(id) } else { None }, "name": name.get_untracked(), "description": desc.get_untracked(), "max_score": num(&max.get_untracked()).unwrap_or(0)});
                        client::act_then("/dd/api/admin/criteria/save", body, a.err, move || { edit.set(None); a.reload(); });
                    }>
                        <input class="dd-input" aria-label=tr(l, "dd.crit.name") placeholder=tr(l, "dd.crit.name") required prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e)) />
                        <input class="dd-input dd-input--num" type="number" min="1" max="100" aria-label=tr(l, "dd.crit.max") prop:value=move || max.get() on:input=move |e| max.set(event_target_value(&e)) />
                        <input class="dd-input" aria-label=tr(l, "dd.crit.desc") placeholder=tr(l, "dd.crit.desc") prop:value=move || desc.get() on:input=move |e| desc.set(event_target_value(&e)) />
                        <button class="btn btn--secondary btn--sm" type="submit">{tr(l, "dd.save")}</button>
                        <button class="dd-link" type="button" on:click=move |_| edit.set(None)>{tr(l, "dd.cancel")}</button>
                    </form>
                }.into_any(),
            }}
        </section>
    }
    .into_any()
}

pub fn confirm(msg: &str) -> bool {
    #[cfg(feature = "hydrate")]
    {
        web_sys::window()
            .and_then(|w| w.confirm_with_message(msg).ok())
            .unwrap_or(false)
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = msg;
        false
    }
}

#[component]
fn TeamsTab(a: Adm) -> impl IntoView {
    let l = lang();
    let teams = Memo::new(move |_| {
        a.st.with(|s| s.as_ref().map(|s| s.teams.clone()).unwrap_or_default())
    });
    let edit: RwSignal<Option<i64>> = RwSignal::new(None);
    let name = RwSignal::new(String::new());
    let project = RwSignal::new(String::new());
    let entry = RwSignal::new(String::new());
    let active = RwSignal::new(true);
    let bulk = RwSignal::new(String::new());
    let show_bulk = RwSignal::new(false);
    let shown_link: RwSignal<Option<(i64, String, String)>> = RwSignal::new(None);
    let start = move |t: Option<AdminTeam>| {
        edit.set(Some(t.as_ref().map(|t| t.id).unwrap_or(0)));
        name.set(t.as_ref().map(|t| t.name.clone()).unwrap_or_default());
        project.set(t.as_ref().map(|t| t.project.clone()).unwrap_or_default());
        entry.set(
            t.as_ref()
                .and_then(|t| t.entry_score)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        active.set(t.as_ref().map(|t| t.active).unwrap_or(true));
    };
    let pptx = move || a.st.with(|s| s.as_ref().map(|s| s.pptx).unwrap_or(false));
    view! {
        <section class="card">
            <div class="dd-row dd-row--between">
                <h2>{tr(l, "dd.tab.teams")}</h2>
                <div class="dd-row">
                    <button type="button" class="btn btn--secondary btn--sm" disabled=move || a.ro() on:click=move |_| start(None)>{tr(l, "dd.team.add")}</button>
                    <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| show_bulk.update(|v| *v = !*v)>{tr(l, "dd.team.bulk")}</button>
                    <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| a.post("/dd/api/admin/teams/import", json!({}))>{tr(l, "dd.team.from_program")}</button>
                </div>
            </div>
            {move || show_bulk.get().then(|| view! {
                <form class="dd-bulk" on:submit=move |e: leptos::ev::SubmitEvent| {
                    e.prevent_default();
                    let names: Vec<String> = bulk.get_untracked().lines().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                    leptos::task::spawn_local(async move {
                        for n in names {
                            let (name, project) = match n.split_once(';') {
                                Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
                                None => (n.clone(), String::new()),
                            };
                            if let Err(f) = client::post::<serde_json::Value>("/dd/api/admin/teams/save", json!({"name": name, "project": project})).await {
                                a.err.try_set(Some(f));
                                break;
                            }
                        }
                        show_bulk.set(false);
                        bulk.set(String::new());
                        a.reload();
                    });
                }>
                    <label class="dd-label" for="dd-bulk">{tr(l, "dd.team.bulk_help")}</label>
                    <textarea id="dd-bulk" class="dd-input" rows="5" prop:value=move || bulk.get() on:input=move |e| bulk.set(event_target_value(&e))></textarea>
                    <button class="btn btn--secondary btn--sm" type="submit">{tr(l, "dd.team.bulk_add")}</button>
                </form>
            })}
            {move || edit.get().map(|id| view! {
                <form class="dd-inline-form" on:submit=move |e: leptos::ev::SubmitEvent| {
                    e.prevent_default();
                    let body = json!({"id": if id > 0 { Some(id) } else { None }, "name": name.get_untracked(), "project": project.get_untracked(), "entry_score": fnum(&entry.get_untracked()), "active": active.get_untracked()});
                    client::act_then("/dd/api/admin/teams/save", body, a.err, move || { edit.set(None); a.reload(); });
                }>
                    <input class="dd-input" required aria-label=tr(l, "dd.team.name") placeholder=tr(l, "dd.team.name") prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e)) />
                    <input class="dd-input" aria-label=tr(l, "dd.team.project") placeholder=tr(l, "dd.team.project") prop:value=move || project.get() on:input=move |e| project.set(event_target_value(&e)) />
                    <input class="dd-input dd-input--num" aria-label=tr(l, "dd.entry") placeholder=tr(l, "dd.entry") prop:value=move || entry.get() on:input=move |e| entry.set(event_target_value(&e)) />
                    <label class="dd-check"><input type="checkbox" prop:checked=move || active.get() on:change=move |e| active.set(event_target_checked(&e)) />{tr(l, "dd.team.active")}</label>
                    <button class="btn btn--secondary btn--sm" type="submit">{tr(l, "dd.save")}</button>
                    <button class="dd-link" type="button" on:click=move |_| edit.set(None)>{tr(l, "dd.cancel")}</button>
                </form>
            })}
            {move || shown_link.get().map(|(_, link, svg)| view! {
                <div class="dd-linkbox" role="status">
                    <div class="dd-qr" inner_html=svg></div>
                    <div>
                        <p class="dd-small muted">{tr(l, "dd.team.link_once")}</p>
                        <p class="dd-mono">{link.clone()}</p>
                        <button type="button" class="dd-link" on:click=move |_| client::copy_text(&link)>{tr(l, "dd.copy")}</button>
                        <button type="button" class="dd-link" on:click=move |_| shown_link.set(None)>{tr(l, "dd.close")}</button>
                    </div>
                </div>
            })}
            <p class="muted dd-small">{move || if pptx() { tr(l, "dd.team.pptx_on") } else { tr(l, "dd.team.pptx_off") }}</p>
            <table class="dd-table">
                <thead><tr>
                    <th class="num">"#"</th><th>{tr(l, "dd.team.name")}</th><th class="num">{tr(l, "dd.entry")}</th>
                    <th>{tr(l, "dd.team.pres")}</th><th>{tr(l, "dd.team.code")}</th><th></th>
                </tr></thead>
                <tbody>
                    <For each=move || teams.get() key=|t| format!("{}-{}-{}-{:?}-{:?}-{}", t.id, t.name, t.order_index, t.code, t.presentation.as_ref().map(|p| p.id), t.active) let:t>
                        {
                            let id = t.id;
                            let t2 = t.clone();
                            let form_id = format!("dd-up-{id}");
                            let form_id2 = form_id.clone();
                            view! {
                                <tr class=if t.active { "" } else { "is-off" }>
                                    <td class="num">{t.order_index + 1}</td>
                                    <td><b>{t.name.clone()}</b><br /><span class="muted dd-small">{t.project.clone()}</span></td>
                                    <td class="num">{fmt2(t.entry_score)}</td>
                                    <td>
                                        {t.presentation.clone().map(|p| view! {
                                            <a href=p.url.clone() target="_blank" rel="noopener">{format!("{} ({} {})", p.name, p.pages.map(|x| x.to_string()).unwrap_or("?".into()), tr(l, "dd.pages"))}</a>
                                        })}
                                        <form id=form_id.clone() class="dd-upload" on:change=move |_| {
                                            let fid = form_id2.clone();
                                            leptos::task::spawn_local(async move {
                                                match client::upload(&format!("/dd/api/admin/teams/upload/{id}"), &fid).await {
                                                    Ok(_) => a.reload(),
                                                    Err(f) => { a.err.try_set(Some(f)); }
                                                }
                                            });
                                        }>
                                            <label class="dd-link">
                                                {tr(l, "dd.team.upload")}
                                                <input type="file" name="file" accept=move || if pptx() { ".pdf,.pptx,application/pdf" } else { ".pdf,application/pdf" } hidden disabled=move || a.ro() />
                                            </label>
                                        </form>
                                    </td>
                                    <td>
                                        <span class="dd-mono">{t.code.clone().unwrap_or_default()}</span>
                                        <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| {
                                            leptos::task::spawn_local(async move {
                                                match client::post::<serde_json::Value>("/dd/api/admin/teams/code", json!({"id": id})).await {
                                                    Ok(v) => {
                                                        shown_link.set(Some((id, v["link"].as_str().unwrap_or_default().to_string(), v["qr_svg"].as_str().unwrap_or_default().to_string())));
                                                        a.reload();
                                                    }
                                                    Err(f) => { a.err.try_set(Some(f)); }
                                                }
                                            });
                                        }>{if t.code.is_some() { tr(l, "dd.team.code_new") } else { tr(l, "dd.team.code_make") }}</button>
                                    </td>
                                    <td class="dd-actions">
                                        <button type="button" class="dd-icon-btn" aria-label=tr(l, "dd.up") disabled=move || a.ro() on:click=move |_| a.post("/dd/api/admin/teams/move", json!({"id": id, "dir": -1}))>"↑"</button>
                                        <button type="button" class="dd-icon-btn" aria-label=tr(l, "dd.down") disabled=move || a.ro() on:click=move |_| a.post("/dd/api/admin/teams/move", json!({"id": id, "dir": 1}))>"↓"</button>
                                        <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| start(Some(t2.clone()))>{tr(l, "dd.edit")}</button>
                                        <button type="button" class="dd-link dd-danger" disabled=move || a.ro() on:click=move |_| {
                                            if confirm(tr(l, "dd.team.confirm_delete")) {
                                                a.post("/dd/api/admin/teams/delete", json!({"id": id}));
                                            }
                                        }>{tr(l, "dd.delete")}</button>
                                    </td>
                                </tr>
                            }
                        }
                    </For>
                </tbody>
            </table>
        </section>
    }
    .into_any()
}

#[component]
fn JurorsTab(a: Adm) -> impl IntoView {
    let l = lang();
    let jurors = Memo::new(move |_| {
        a.st.with(|s| s.as_ref().map(|s| s.jurors.clone()).unwrap_or_default())
    });
    let name = RwSignal::new(String::new());
    let ttl = RwSignal::new("24".to_string());
    let invites: RwSignal<Vec<Invite>> = RwSignal::new(Vec::new());
    let pick = Memo::new(move |_| {
        a.st.with(|s| s.as_ref().and_then(|s| s.juror_pick_link.clone()))
    });
    let pick_svg: RwSignal<Option<String>> = RwSignal::new(None);
    let ttl_h = move || num(&ttl.get_untracked()).unwrap_or(24);
    let add_invite = move |i: Invite| {
        invites.update(|v| {
            v.retain(|x| x.juror_id != i.juror_id);
            v.insert(0, i);
        })
    };
    view! {
        <section class="card">
            <h2>{tr(l, "dd.tab.jurors")}</h2>
            <form class="dd-inline-form" on:submit=move |e: leptos::ev::SubmitEvent| {
                e.prevent_default();
                let body = json!({"name": name.get_untracked(), "ttl_h": ttl_h()});
                leptos::task::spawn_local(async move {
                    match client::post::<Invite>("/dd/api/admin/jurors/add", body).await {
                        Ok(i) => { add_invite(i); name.set(String::new()); a.reload(); }
                        Err(f) => { a.err.try_set(Some(f)); }
                    }
                });
            }>
                <input class="dd-input" aria-label=tr(l, "dd.jur.name") placeholder=tr(l, "dd.jur.name_opt") prop:value=move || name.get() on:input=move |e| name.set(event_target_value(&e)) />
                <select class="dd-input" aria-label=tr(l, "dd.jur.ttl") on:change=move |e| ttl.set(event_target_value(&e))>
                    <option value="24" selected=true>{tr(l, "dd.jur.ttl24")}</option>
                    <option value="72">{tr(l, "dd.jur.ttl72")}</option>
                </select>
                <button class="btn btn--secondary btn--sm" type="submit" disabled=move || a.ro()>{tr(l, "dd.jur.add")}</button>
                <button class="dd-link" type="button" disabled=move || a.ro() on:click=move |_| {
                    leptos::task::spawn_local(async move {
                        match client::post::<Vec<Invite>>("/dd/api/admin/jurors/bulk", json!({"ttl_h": ttl_h()})).await {
                            Ok(v) => { for i in v { add_invite(i); } a.reload(); }
                            Err(f) => { a.err.try_set(Some(f)); }
                        }
                    });
                }>{tr(l, "dd.jur.bulk")}</button>
            </form>
            <div class="dd-invites">
                <For each=move || invites.get() key=|i| (i.juror_id, i.link.clone()) let:i>
                    <figure class="dd-invite">
                        <div class="dd-qr" inner_html=i.qr_svg.clone()></div>
                        <figcaption>
                            <b>{i.name.clone()}</b>
                            <span class="dd-mono dd-small">{i.link.clone()}</span>
                            <span class="muted dd-small">{format!("{} {}", tr(l, "dd.jur.valid_until"), fmt_local(i.expires_at))}</span>
                        </figcaption>
                    </figure>
                </For>
            </div>
            <table class="dd-table">
                <thead><tr><th>{tr(l, "dd.jur.name")}</th><th>{tr(l, "dd.jur.state")}</th><th class="num">{tr(l, "dd.jur.scored")}</th><th></th></tr></thead>
                <tbody>
                    <For each=move || jurors.get() key=|j| format!("{}-{}-{}-{}-{}-{:?}", j.id, j.name, j.active, j.claimed, j.scored, j.invite_expires_at) let:j>
                        {
                            let id = j.id;
                            let active = j.active;
                            view! {
                                <tr class=if j.active { "" } else { "is-off" }>
                                    <td>{j.name.clone()}</td>
                                    <td class="dd-small">
                                        {if j.claimed { tr(l, "dd.jur.claimed") } else if j.invite_expires_at.is_some() { tr(l, "dd.jur.invited") } else { tr(l, "dd.jur.no_invite") }}
                                        {(!j.active).then(|| format!(" ({})", tr(l, "dd.jur.off")))}
                                    </td>
                                    <td class="num">{j.scored}</td>
                                    <td class="dd-actions">
                                        <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| {
                                            let body = json!({"id": id, "ttl_h": ttl_h()});
                                            leptos::task::spawn_local(async move {
                                                match client::post::<Invite>("/dd/api/admin/jurors/invite", body).await {
                                                    Ok(i) => { add_invite(i); a.reload(); }
                                                    Err(f) => { a.err.try_set(Some(f)); }
                                                }
                                            });
                                        }>{tr(l, "dd.jur.new_qr")}</button>
                                        <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| a.post("/dd/api/admin/jurors/save", json!({"id": id, "active": !active}))>
                                            {if active { tr(l, "dd.jur.disable") } else { tr(l, "dd.jur.enable") }}
                                        </button>
                                        <button type="button" class="dd-link dd-danger" disabled=move || a.ro() on:click=move |_| {
                                            if confirm(tr(l, "dd.jur.confirm_delete")) {
                                                a.post("/dd/api/admin/jurors/delete", json!({"id": id}));
                                            }
                                        }>{tr(l, "dd.delete")}</button>
                                    </td>
                                </tr>
                            }
                        }
                    </For>
                </tbody>
            </table>
            <h3>{tr(l, "dd.jur.shared")}</h3>
            <p class="muted dd-small">{tr(l, "dd.jur.shared_help")}</p>
            {move || match pick.get() {
                Some(link) => {
                    let link2 = link.clone();
                    view! {
                        <div class="dd-linkbox">
                            {move || pick_svg.get().map(|s| view! { <div class="dd-qr" inner_html=s></div> })}
                            <div>
                                <p class="dd-mono">{link.clone()}</p>
                                <button type="button" class="dd-link" on:click=move |_| client::copy_text(&link2)>{tr(l, "dd.copy")}</button>
                                <button type="button" class="dd-link dd-danger" disabled=move || a.ro() on:click=move |_| { pick_svg.set(None); a.post("/dd/api/admin/juror-pick", json!({"on": false})); }>{tr(l, "dd.jur.shared_off")}</button>
                            </div>
                        </div>
                    }.into_any()
                }
                None => view! {
                    <button type="button" class="btn btn--secondary btn--sm" disabled=move || a.ro() on:click=move |_| {
                        leptos::task::spawn_local(async move {
                            match client::post::<serde_json::Value>("/dd/api/admin/juror-pick", json!({"on": true})).await {
                                Ok(v) => { pick_svg.set(v["qr_svg"].as_str().map(String::from)); a.reload(); }
                                Err(f) => { a.err.try_set(Some(f)); }
                            }
                        });
                    }>{tr(l, "dd.jur.shared_on")}</button>
                }.into_any(),
            }}
        </section>
    }
    .into_any()
}

#[component]
fn ScreensTab(a: Adm) -> impl IntoView {
    let l = lang();
    let slug = move || {
        a.st.with(|s| s.as_ref().map(|s| s.org_slug.clone()).unwrap_or_default())
    };
    let screens = [
        ("stage", "dd.screen.stage", "dd.screens.stage_help"),
        ("timer", "dd.screen.timer", "dd.screens.timer_help"),
        ("speaker", "dd.screen.speaker", "dd.screens.speaker_help"),
        ("reveal", "dd.screen.reveal", "dd.screens.reveal_help"),
    ];
    view! {
        <section class="card">
            <h2>{tr(l, "dd.tab.screens")}</h2>
            <p class="muted">{tr(l, "dd.screens.help")}</p>
            <ul class="dd-screens">
                {screens.into_iter().map(|(k, title, help)| view! {
                    <li>
                        <a href=move || format!("/o/{}/{k}", slug()) target="_blank" rel="noopener"><b>{tr(l, title)}</b></a>
                        <span class="dd-mono dd-small">{move || format!("/o/{}/{k}", slug())}</span>
                        <span class="muted dd-small">{tr(l, help)}</span>
                    </li>
                }).collect_view()}
            </ul>
            <h3>{tr(l, "dd.exports")}</h3>
            <div class="dd-row">
                <a class="btn btn--secondary btn--sm" href="/dd/api/admin/results.xlsx" rel="external">{tr(l, "dd.export.xlsx")}</a>
                <a class="btn btn--secondary btn--sm" href="/dd/admin/results.html" target="_blank" rel="external">{tr(l, "dd.export.pdf")}</a>
                <a class="btn btn--secondary btn--sm" href="/dd/api/admin/history.xlsx" rel="external">{tr(l, "dd.export.history")}</a>
            </div>
        </section>
    }
    .into_any()
}

// ---------------- live panel ----------------

#[component]
fn TimerControls(a: Adm, big: bool) -> impl IntoView {
    let l = lang();
    let ro = move || a.ro();
    let running = move || {
        a.st.with(|s| s.as_ref().map(|s| s.stage.timer.running).unwrap_or(false))
    };
    let tm = move |action: &'static str| a.stage("/dd/api/admin/timer", json!({"action": action}));
    view! {
        <div class=if big { "dd-tctl dd-tctl--big" } else { "dd-tctl" }>
            <button type="button" class="dd-btn dd-btn--primary" disabled=ro on:click=move |_| tm("toggle")>
                {move || if running() { tr(l, "dd.t.pause") } else { tr(l, "dd.t.start") }}
            </button>
            <button type="button" class="dd-btn" disabled=ro on:click=move |_| a.stage("/dd/api/admin/timer/adjust", json!({"add_sec": -30}))>"-30"</button>
            <button type="button" class="dd-btn" disabled=ro on:click=move |_| a.stage("/dd/api/admin/timer/adjust", json!({"add_sec": 30}))>"+30"</button>
            <button type="button" class="dd-btn" disabled=ro on:click=move |_| tm("pitch")>{tr(l, "dd.t.pitch")}</button>
            <button type="button" class="dd-btn" disabled=ro on:click=move |_| tm("qa")>{tr(l, "dd.t.qa")}</button>
            <button type="button" class="dd-btn" disabled=ro on:click=move |_| tm("reset")>{tr(l, "dd.t.reset")}</button>
        </div>
    }
    .into_any()
}

#[component]
fn StageCard(a: Adm) -> impl IntoView {
    let l = lang();
    let v = Memo::new(move |_| {
        a.st.with(|s| {
            s.as_ref()
                .map(|s| view_of(&s.stage.timer, a.clock.now.get()))
        })
    });
    let frac = Signal::derive(move || {
        v.get()
            .map(|v| {
                if v.phase_total > 0 {
                    v.remaining_exact / v.phase_total as f64
                } else {
                    0.0
                }
            })
            .unwrap_or(1.0)
    });
    let cls = Signal::derive(move || {
        v.get()
            .map(|v| {
                format!(
                    "{} {}",
                    urgency(&v),
                    if v.kind == Phase::Qa { "is-qa" } else { "" }
                )
            })
            .unwrap_or_default()
    });
    let label =
        Signal::derive(move || v.get().map(|v| clock_text(v.remaining)).unwrap_or_default());
    let ro = move || a.ro();
    let mode = move || {
        a.st.with(|s| {
            s.as_ref()
                .map(|s| s.stage.show.mode.clone())
                .unwrap_or_default()
        })
    };
    view! {
        <section class="card dd-stagecard" aria-label=tr(l, "dd.live.stage")>
            <div class="dd-stagecard__top">
                <div class="dd-stagecard__ring"><Ring frac class=cls label /></div>
                <div class="dd-stagecard__info">
                    <p class="muted dd-small">{tr(l, "dd.live.on_stage")}</p>
                    <p class="dd-stagecard__team">{move || a.st.with(|s| s.as_ref().and_then(|s| s.stage.team.as_ref().map(|t| t.name.clone())).unwrap_or_else(|| tr(l, "dd.live.nobody").to_string()))}</p>
                    <p class="muted">{move || v.get().map(|v| tr(l, phase_key(v.kind))).unwrap_or("")}</p>
                    <div class="dd-row">
                        <button type="button" class="dd-btn" disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/step", json!({"dir": -1}))>{tr(l, "dd.live.prev")}</button>
                        <button type="button" class="dd-btn dd-btn--primary" disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/step", json!({"dir": 1}))>{tr(l, "dd.live.next")}</button>
                        <button type="button" class="dd-btn" disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/team", json!({"team_id": null}))>{tr(l, "dd.live.clear")}</button>
                    </div>
                </div>
            </div>
            <TimerControls a big=false />
            <div class="dd-row dd-row--wrap">
                <span class="muted dd-small">{tr(l, "dd.live.screen")}</span>
                <button type="button" class=move || if mode() != "timer" { "dd-btn is-on" } else { "dd-btn" } disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/mode", json!({"mode": "pres"}))>{tr(l, "dd.live.mode_pres")}</button>
                <button type="button" class=move || if mode() == "timer" { "dd-btn is-on" } else { "dd-btn" } disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/mode", json!({"mode": "timer"}))>{tr(l, "dd.live.mode_timer")}</button>
                <span class="muted dd-small">{move || a.st.with(|s| s.as_ref().map(|s| format!("{} {}{}", tr(l, "dd.screen.slide"), s.stage.show.slide, s.stage.show.pres.as_ref().and_then(|p| p.pages).map(|p| format!(" / {p}")).unwrap_or_default())).unwrap_or_default())}</span>
                <button type="button" class="dd-icon-btn" aria-label=tr(l, "dd.live.slide_prev") disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/slide", json!({"delta": -1}))>"←"</button>
                <button type="button" class="dd-icon-btn" aria-label=tr(l, "dd.live.slide_next") disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/slide", json!({"delta": 1}))>"→"</button>
            </div>
        </section>
    }
    .into_any()
}

#[component]
pub fn LiveView() -> impl IntoView {
    let a = use_admin(250, true);
    let l = lang();
    view! {
        <AppFrame>
            <Head a title="dd.title.live" active="/demoday/live" />
            <Show when=move || a.st.with(|s| s.is_some())>
                <div class="dd-live">
                    <div class="dd-live__main">
                        <div class="dd-row dd-row--between">
                            <Conn connected=a.connected />
                            <label class="dd-check">
                                <input type="checkbox" prop:checked=move || a.st.with(|s| s.as_ref().map(|s| s.locked).unwrap_or(false)) disabled=move || a.ro()
                                    on:change=move |e| a.post("/dd/api/admin/lock", json!({"locked": event_target_checked(&e)})) />
                                {tr(l, "dd.live.lock")}
                            </label>
                        </div>
                        <StageCard a />
                        <Progress a />
                        <ResultsCard a />
                        <FinalOrderCard a />
                        <RevealCard a />
                    </div>
                    <aside class="dd-live__side">
                        <OrderCard a />
                    </aside>
                </div>
            </Show>
        </AppFrame>
    }
    .into_any()
}

#[component]
fn OrderCard(a: Adm) -> impl IntoView {
    let l = lang();
    let teams = Memo::new(move |_| {
        a.st.with(|s| {
            s.as_ref()
                .map(|s| {
                    s.teams
                        .iter()
                        .filter(|t| t.active)
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let cur = Memo::new(move |_| {
        a.st.with(|s| s.as_ref().and_then(|s| s.stage.team.as_ref().map(|t| t.id)))
    });
    view! {
        <section class="card dd-order" aria-label=tr(l, "dd.live.order")>
            <h2>{tr(l, "dd.live.order")}</h2>
            <ol>
                <For each=move || teams.get() key=|t| (t.id, t.name.clone(), t.presentation.is_some()) let:t>
                    {
                        let id = t.id;
                        view! {
                            <li class=move || if cur.get() == Some(id) { "is-on" } else { "" }>
                                <button type="button" disabled=move || a.ro() on:click=move |_| a.stage("/dd/api/admin/stage/team", json!({"team_id": id}))>
                                    <span class="dd-order__name">{t.name.clone()}</span>
                                    <span class="muted dd-small">{if t.presentation.is_some() { tr(l, "dd.live.has_pres") } else { tr(l, "dd.live.no_pres") }}</span>
                                </button>
                            </li>
                        }
                    }
                </For>
            </ol>
        </section>
    }
    .into_any()
}

#[component]
fn Progress(a: Adm) -> impl IntoView {
    let l = lang();
    let data = Memo::new(move |_| {
        a.st.with(|s| {
            s.as_ref().map(|s| {
                (
                    s.jurors
                        .iter()
                        .filter(|j| j.active)
                        .cloned()
                        .collect::<Vec<_>>(),
                    s.teams
                        .iter()
                        .filter(|t| t.active)
                        .map(|t| (t.id, t.name.clone()))
                        .collect::<Vec<_>>(),
                    s.results.matrix.clone(),
                    s.criteria.len() as i64,
                    s.stage.team.as_ref().map(|t| t.id),
                )
            })
        })
    });
    move || {
        let Some((jurors, teams, matrix, ncrit, cur)) = data.get() else {
            return ().into_any();
        };
        let online = a.online.get();
        let prog = a.progress.get();
        view! {
            <section class="card" aria-label=tr(l, "dd.live.progress")>
                <div class="dd-row dd-row--between">
                    <h2>{tr(l, "dd.live.progress")}</h2>
                    {cur.map(|tid| view! {
                        <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| a.post("/dd/api/admin/nudge", json!({"team_id": tid}))>{tr(l, "dd.live.nudge")}</button>
                    })}
                </div>
                <div class="dd-scroll">
                    <table class="dd-table dd-matrix">
                        <thead><tr><th>{tr(l, "dd.jur.name")}</th>{teams.iter().map(|(id, n)| view! { <th class=if Some(*id) == cur { "is-on" } else { "" } title=n.clone()>{short(n)}</th> }).collect_view()}</tr></thead>
                        <tbody>
                            {jurors.into_iter().map(|j| {
                                let on = online.contains(&j.id);
                                view! {
                                    <tr>
                                        <th scope="row"><span class=if on { "dd-dot is-on" } else { "dd-dot" } title=if on { tr(l, "dd.live.online") } else { tr(l, "dd.live.offline") }></span>{j.name.clone()}</th>
                                        {teams.iter().map(|(tid, _)| {
                                            let done = matrix.get(tid).and_then(|m| m.get(&j.id)).copied().flatten();
                                            let draft = prog.iter().find(|p| p.0 == j.id && p.1 == *tid).map(|p| p.2);
                                            let (cls, txt) = match (done, draft) {
                                                (Some(v), _) => ("is-done", format!("{v:.0}")),
                                                (None, Some(f)) if f > 0 => ("is-draft", format!("{f}/{ncrit}")),
                                                _ => ("", String::new()),
                                            };
                                            view! { <td class=format!("dd-cell {cls}")>{txt}</td> }
                                        }).collect_view()}
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </section>
        }.into_any()
    }
}

fn short(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() > 10 {
        c[..9].iter().collect::<String>() + "."
    } else {
        s.to_string()
    }
}

#[component]
fn ResultsCard(a: Adm) -> impl IntoView {
    let l = lang();
    let r = Memo::new(move |_| a.st.with(|s| s.as_ref().map(|s| s.results.clone())));
    move || {
        let Some(r) = r.get() else {
            return ().into_any();
        };
        view! {
            <section class="card" aria-label=tr(l, "dd.live.results")>
                <div class="dd-row dd-row--between">
                    <h2>{tr(l, "dd.live.results")}</h2>
                    <span class="muted dd-small">{format!("{} {} / {}", tr(l, "dd.live.scores_in"), r.done, r.need)}</span>
                </div>
                <table class="dd-table">
                    <thead><tr>
                        <th class="num">{tr(l, "dd.rank")}</th><th>{tr(l, "dd.team.name")}</th>
                        {r.include_entry.then(|| view! { <th class="num">{tr(l, "dd.entry")}</th> })}
                        <th class="num">{tr(l, "dd.demo")}</th><th class="num">{tr(l, "dd.final")}</th><th class="num">{tr(l, "dd.jurors_n")}</th>
                    </tr></thead>
                    <tbody>
                        {r.ranking.iter().map(|t| view! {
                            <tr class=if t.incomplete { "is-warn" } else { "" }>
                                <td class="num">{t.rank.map(|x| x.to_string()).unwrap_or_default()}</td>
                                <td>{t.name.clone()}</td>
                                {r.include_entry.then(|| view! { <td class="num">{fmt2(t.entry)}</td> })}
                                <td class="num">{fmt2(t.demo)}</td>
                                <td class="num"><b>{fmt2(t.score)}</b></td>
                                <td class="num">{t.n}</td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
                <div class="dd-row">
                    <a class="dd-link" href="/dd/api/admin/results.xlsx" rel="external">{tr(l, "dd.export.xlsx")}</a>
                    <a class="dd-link" href="/dd/admin/results.html" target="_blank" rel="external">{tr(l, "dd.export.pdf")}</a>
                </div>
            </section>
        }.into_any()
    }
}

/// "Yekun sıra": the jurors' final decision can reorder the reveal.
#[component]
fn FinalOrderCard(a: Adm) -> impl IntoView {
    let l = lang();
    // (current order with names, manual?)
    let cur = Memo::new(move |_| {
        a.st.with(|s| {
            s.as_ref().map(|s| {
                let ranked: Vec<(i64, String)> = s
                    .results
                    .ranking
                    .iter()
                    .filter(|t| t.rank.is_some())
                    .map(|t| (t.team_id, t.name.clone()))
                    .collect();
                match &s.final_order {
                    Some(o) if !o.is_empty() => {
                        let mut v: Vec<(i64, String)> = o
                            .iter()
                            .filter_map(|id| ranked.iter().find(|(t, _)| t == id).cloned())
                            .collect();
                        v.extend(ranked.iter().filter(|(t, _)| !o.contains(t)).cloned());
                        (v, true)
                    }
                    _ => (ranked, false),
                }
            })
        })
    });
    let edit: RwSignal<Option<Vec<(i64, String)>>> = RwSignal::new(None);
    let swap = move |i: usize, j: usize| {
        edit.update(|e| {
            if let Some(v) = e {
                if i < v.len() && j < v.len() {
                    v.swap(i, j);
                }
            }
        })
    };
    move || {
        let Some((order, manual)) = cur.get() else {
            return ().into_any();
        };
        if order.len() < 2 {
            return ().into_any();
        }
        let order2 = order.clone();
        view! {
            <section class="card" aria-label=tr(l, "dd.final.title")>
                <div class="dd-row dd-row--between">
                    <h2>{tr(l, "dd.final.title")}</h2>
                    <span class="muted dd-small">{if manual { tr(l, "dd.final.manual") } else { tr(l, "dd.final.by_score") }}</span>
                </div>
                <p class="muted dd-small">{tr(l, "dd.final.help")}</p>
                {move || match edit.get() {
                    None => view! {
                        <ol class="dd-final">
                            {order.iter().enumerate().map(|(i, (_, n))| view! { <li><span class="dd-final__no">{i + 1}</span><span class="dd-final__name">{n.clone()}</span></li> }).collect_view()}
                        </ol>
                        <div class="dd-row">
                            <button type="button" class="dd-btn" disabled=move || a.ro() on:click={
                                let o = order2.clone();
                                move |_| edit.set(Some(o.clone()))
                            }>{tr(l, "dd.final.change")}</button>
                            {manual.then(|| view! {
                                <button type="button" class="dd-link" disabled=move || a.ro()
                                    on:click=move |_| a.post("/dd/api/admin/final-order", json!({"order": null}))>{tr(l, "dd.final.reset")}</button>
                            })}
                        </div>
                    }.into_any(),
                    Some(v) => {
                        let n = v.len();
                        view! {
                            <ol class="dd-final dd-final--edit">
                                {v.iter().enumerate().map(|(i, (_, name))| view! {
                                    <li>
                                        <span class="dd-final__no">{i + 1}</span>
                                        <span class="dd-final__name">{name.clone()}</span>
                                        <button type="button" class="dd-icon-btn" aria-label=format!("{}: {name}", tr(l, "dd.up")) disabled={i == 0} on:click=move |_| swap(i, i.wrapping_sub(1))>"↑"</button>
                                        <button type="button" class="dd-icon-btn" aria-label=format!("{}: {name}", tr(l, "dd.down")) disabled={i + 1 >= n} on:click=move |_| swap(i, i + 1)>"↓"</button>
                                    </li>
                                }).collect_view()}
                            </ol>
                            <div class="dd-row">
                                <button type="button" class="dd-btn dd-btn--primary" on:click=move |_| {
                                    let ids: Vec<i64> = edit.get_untracked().unwrap_or_default().iter().map(|(id, _)| *id).collect();
                                    a.post("/dd/api/admin/final-order", json!({"order": ids}));
                                    edit.set(None);
                                }>{tr(l, "dd.final.save")}</button>
                                <button type="button" class="dd-link" on:click=move |_| edit.set(None)>{tr(l, "dd.cancel")}</button>
                            </div>
                        }.into_any()
                    }
                }}
            </section>
        }.into_any()
    }
}

#[component]
fn RevealCard(a: Adm) -> impl IntoView {
    let l = lang();
    let rv = Memo::new(move |_| a.st.with(|s| s.as_ref().map(|s| s.reveal.clone())));
    let op = move |o: &'static str| a.post("/dd/api/admin/reveal", json!({"op": o}));
    move || {
        let Some(r) = rv.get() else {
            return ().into_any();
        };
        view! {
            <section class="card" aria-label=tr(l, "dd.live.reveal")>
                <div class="dd-row dd-row--between">
                    <h2>{tr(l, "dd.live.reveal")}</h2>
                    <span class="muted dd-small">{format!("{} / {}", r.step, r.steps_total)}</span>
                </div>
                {if !r.enabled {
                    view! {
                        <p class="muted">{tr(l, "dd.live.reveal_help")}</p>
                        <button type="button" class="btn btn--secondary btn--sm" disabled=move || a.ro() on:click=move |_| if confirm(tr(l, "dd.live.reveal_confirm")) { op("enable") }>{tr(l, "dd.live.reveal_on")}</button>
                    }.into_any()
                } else {
                    view! {
                        {r.stale.then(|| view! { <p class="dd-banner">{tr(l, "dd.live.reveal_stale")}</p> })}
                        <p>{r.next.as_ref().map(|n| format!("{}: {}", tr(l, "dd.live.reveal_next"), if n.kind == "suspense" { format!("{} ({})", domain::demoday::reveal::ordinal(n.rank), tr(l, "dd.reveal.place")) } else { n.names.join(", ") })).unwrap_or_else(|| tr(l, "dd.live.reveal_done").to_string())}</p>
                        <div class="dd-row">
                            <button type="button" class="dd-btn" disabled=move || a.ro() on:click=move |_| op("back")>{tr(l, "dd.back")}</button>
                            <button type="button" class="dd-btn dd-btn--primary" disabled=move || a.ro() || r.next.is_none() on:click=move |_| op("next")>{tr(l, "dd.live.reveal_step")}</button>
                            <button type="button" class="dd-link" disabled=move || a.ro() on:click=move |_| if confirm(tr(l, "dd.live.reveal_reset_confirm")) { op("reset") }>{tr(l, "dd.live.reveal_reset")}</button>
                            <button type="button" class="dd-link dd-danger" disabled=move || a.ro() on:click=move |_| op("disable")>{tr(l, "dd.live.reveal_off")}</button>
                        </div>
                    }.into_any()
                }}
            </section>
        }.into_any()
    }
}

// ---------------- phone remote ----------------

#[component]
pub fn PultView() -> impl IntoView {
    let a = use_admin(250, true);
    let l = lang();
    let v = Memo::new(move |_| {
        a.st.with(|s| {
            s.as_ref()
                .map(|s| view_of(&s.stage.timer, a.clock.now.get()))
        })
    });
    let ro = move || a.ro();
    view! {
        <Title text=format!("{} | munsif.im", tr(l, "dd.nav.pult")) />
        <DdCss />
        <main class="dd-phone dd-pult">
            <ErrLine err=a.err />
            <Gate a />
            <Show when=move || a.st.with(|s| s.is_some())>
                <header class="dd-jhead">
                    <a href="/demoday/live" class="dd-link">{tr(l, "dd.nav.live")}</a>
                    <Conn connected=a.connected />
                </header>
                <p class="dd-pult__team">{move || a.st.with(|s| s.as_ref().and_then(|s| s.stage.team.as_ref().map(|t| t.name.clone())).unwrap_or_else(|| tr(l, "dd.live.nobody").to_string()))}</p>
                <p class=move || format!("dd-pult__clock {}", v.get().map(|v| urgency(&v)).unwrap_or(""))>{move || v.get().map(|v| clock_text(v.remaining)).unwrap_or_default()}</p>
                <p class="dd-pult__phase">{move || v.get().map(|v| tr(l, phase_key(v.kind))).unwrap_or("")}</p>
                <TimerControls a big=true />
                <div class="dd-pult__row">
                    <button type="button" class="dd-btn" disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/slide", json!({"delta": -1}))>{tr(l, "dd.live.slide_prev")}</button>
                    <button type="button" class="dd-btn" disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/slide", json!({"delta": 1}))>{tr(l, "dd.live.slide_next")}</button>
                </div>
                <div class="dd-pult__row">
                    <button type="button" class="dd-btn" disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/step", json!({"dir": -1}))>{tr(l, "dd.live.prev")}</button>
                    <button type="button" class="dd-btn dd-btn--primary" disabled=ro on:click=move |_| a.stage("/dd/api/admin/stage/step", json!({"dir": 1}))>{tr(l, "dd.live.next")}</button>
                </div>
            </Show>
        </main>
    }
    .into_any()
}

// ---------------- printable QR sheet ----------------

#[component]
pub fn QrView() -> impl IntoView {
    let l = lang();
    let sheet: RwSignal<Option<QrSheet>> = RwSignal::new(None);
    let err: RwSignal<Option<Fail>> = RwSignal::new(None);
    let which = RwSignal::new("all");
    Effect::new(move |_| {
        leptos::task::spawn_local(async move {
            match client::get::<QrSheet>("/dd/api/admin/qr").await {
                Ok(s) => {
                    sheet.try_set(Some(s));
                }
                Err(f) => {
                    err.try_set(Some(f));
                }
            }
        });
    });
    let card = move |c: QrCard| {
        view! {
            <figure class="dd-qrcard">
                <div class="dd-qr" inner_html=c.qr_svg.clone()></div>
                <figcaption>
                    <b>{c.title.clone()}</b>
                    <span>{c.sub.clone()}</span>
                    {(!c.code.is_empty()).then(|| view! { <span class="dd-mono">{c.code.clone()}</span> })}
                    <span class="dd-mono dd-small">{c.link.clone()}</span>
                </figcaption>
            </figure>
        }
    };
    view! {
        <Title text=format!("{} | munsif.im", tr(l, "dd.nav.qr")) />
        <DdCss />
        <main class="dd-print">
            <div class="dd-print__bar noprint">
                <a href="/demoday" class="dd-link">{tr(l, "dd.nav.setup")}</a>
                <select class="dd-input" aria-label=tr(l, "dd.qr.which") on:change=move |e| which.set(match event_target_value(&e).as_str() { "teams" => "teams", "jurors" => "jurors", _ => "all" })>
                    <option value="all">{tr(l, "dd.qr.all")}</option>
                    <option value="teams">{tr(l, "dd.tab.teams")}</option>
                    <option value="jurors">{tr(l, "dd.tab.jurors")}</option>
                </select>
                <button type="button" class="btn btn--secondary btn--sm" on:click=move |_| client::print_page()>{tr(l, "dd.print")}</button>
                <p class="muted dd-small">{tr(l, "dd.qr.help")}</p>
            </div>
            <ErrLine err />
            {move || sheet.get().map(|s| view! {
                {(which.get() != "jurors").then(|| view! {
                    <section class="dd-sheet">
                        <h2>{format!("{}: {}", s.event_name, tr(l, "dd.tab.teams"))}</h2>
                        {s.teams.is_empty().then(|| view! { <p class="muted noprint">{tr(l, "dd.qr.no_teams")}</p> })}
                        <div class="dd-qrgrid">{s.teams.clone().into_iter().map(card).collect_view()}</div>
                    </section>
                })}
                {(which.get() != "teams").then(|| view! {
                    <section class="dd-sheet">
                        <h2>{format!("{}: {}", s.event_name, tr(l, "dd.tab.jurors"))}</h2>
                        {s.jurors.is_empty().then(|| view! { <p class="muted noprint">{tr(l, "dd.qr.no_jurors")}</p> })}
                        <div class="dd-qrgrid">{s.jurors.clone().into_iter().map(card).collect_view()}</div>
                    </section>
                })}
            })}
        </main>
    }
    .into_any()
}

// ---------------- history ----------------

#[component]
pub fn HistoryView() -> impl IntoView {
    let a = use_admin(1000, false);
    let l = lang();
    let rows: RwSignal<Vec<HistoryRow>> = RwSignal::new(Vec::new());
    let juror = RwSignal::new(String::new());
    let team = RwSignal::new(String::new());
    let load = move || {
        let mut q = vec!["limit=500".to_string()];
        if !juror.get_untracked().is_empty() {
            q.push(format!("juror={}", juror.get_untracked()));
        }
        if !team.get_untracked().is_empty() {
            q.push(format!("team={}", team.get_untracked()));
        }
        let url = format!("/dd/api/admin/history?{}", q.join("&"));
        leptos::task::spawn_local(async move {
            match client::get::<Vec<HistoryRow>>(&url).await {
                Ok(r) => {
                    rows.try_set(r);
                }
                Err(f) => {
                    a.err.try_set(Some(f));
                }
            }
        });
    };
    Effect::new(move |_| load());
    let kind_key = |k: &str| match k {
        "submit" => "dd.h.submit",
        "update" => "dd.h.update",
        "team.delete" => "dd.h.team_delete",
        "juror.delete" => "dd.h.juror_delete",
        "wipe" => "dd.h.reset",
        _ => "dd.h.other",
    };
    view! {
        <AppFrame>
            <Head a title="dd.title.history" active="/demoday/history" />
            <Show when=move || a.st.with(|s| s.is_some())>
                <section class="card">
                    <div class="dd-row dd-row--wrap">
                        <select class="dd-input" aria-label=tr(l, "dd.jur.name") on:change=move |e| { juror.set(event_target_value(&e)); load(); }>
                            <option value="">{tr(l, "dd.h.all_jurors")}</option>
                            {move || a.st.with(|s| s.as_ref().map(|s| s.jurors.iter().map(|j| view! { <option value=j.id.to_string()>{j.name.clone()}</option> }).collect_view()))}
                        </select>
                        <select class="dd-input" aria-label=tr(l, "dd.team.name") on:change=move |e| { team.set(event_target_value(&e)); load(); }>
                            <option value="">{tr(l, "dd.h.all_teams")}</option>
                            {move || a.st.with(|s| s.as_ref().map(|s| s.teams.iter().map(|t| view! { <option value=t.id.to_string()>{t.name.clone()}</option> }).collect_view()))}
                        </select>
                        <a class="btn btn--secondary btn--sm" href="/dd/api/admin/history.xlsx" rel="external">{tr(l, "dd.export.history")}</a>
                    </div>
                    <table class="dd-table dd-history">
                        <thead><tr><th>{tr(l, "dd.h.when")}</th><th>{tr(l, "dd.h.what")}</th><th>{tr(l, "dd.jur.name")}</th><th>{tr(l, "dd.team.name")}</th><th>{tr(l, "dd.h.values")}</th><th class="num">{tr(l, "dd.h.total")}</th></tr></thead>
                        <tbody>
                            <For each=move || rows.get() key=|r| r.id let:r>
                                <tr>
                                    <td class="dd-small">{fmt_local(r.at)}</td>
                                    <td>{tr(l, kind_key(&r.kind))}{r.count.map(|c| format!(" ({c})"))}</td>
                                    <td>{r.juror_name.clone()}</td>
                                    <td>{r.team_name.clone()}</td>
                                    <td class="dd-small">
                                        {r.values.iter().map(|v| {
                                            let changed = v.prev.is_some() && v.prev != Some(v.v);
                                            view! {
                                                <span class=if changed { "dd-hv is-changed" } else { "dd-hv" }>
                                                    {format!("{}: {}{}", v.name, v.prev.filter(|_| changed).map(|p| format!("{p} > ")).unwrap_or_default(), v.v)}
                                                </span>
                                            }
                                        }).collect_view()}
                                        {(!r.note.is_empty()).then(|| view! { <span class="dd-hv muted">{format!("\"{}\"", r.note)}</span> })}
                                    </td>
                                    <td class="num">{r.prev_total.filter(|p| Some(*p) != r.total).map(|p| format!("{} > ", fmt2(Some(p))))}{fmt2(r.total)}</td>
                                </tr>
                            </For>
                        </tbody>
                    </table>
                </section>
            </Show>
        </AppFrame>
    }
    .into_any()
}
