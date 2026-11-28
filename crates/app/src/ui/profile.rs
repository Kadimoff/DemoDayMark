//! Profile, settings, team page and the notification list.

use super::learn::{ScoreBlock, TaskList};
use super::{
    hard_go, num1, pct, use_lang, ActionError, ActionOk, AppFrame, Avatar, Empty, ErrorBox, Icon,
    Loading, MeRes, PageHead,
};
use crate::api::*;
use crate::i18n::{t, tf};
use crate::svg;
use leptos::form::ActionForm;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

#[component]
pub fn ProfileView() -> impl IntoView {
    let l = use_lang();
    let params = use_params_map();
    let uid = move || params.read().get("id").and_then(|s| s.parse::<i64>().ok());
    let data = Resource::new(uid, get_profile);
    let tab = RwSignal::new(0u8);
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(p) => {
                            let role_key = format!("role.{}", p.role);
                            let radar = svg::radar(
                                &p.skills,
                                (!p.median.is_empty()).then_some(p.median.as_slice()),
                                &tf(l, "profile.radar_label", &[&p.full_name]),
                            );
                            let n_tasks = p.tasks.len();
                            let xp_done: i64 = p.modules_done.iter().map(|m| m.xp as i64).sum();
                            let sub = match &p.team {
                                Some((_, n)) => format!("{}, {n}", t(l, &role_key)),
                                None => t(l, &role_key).to_string(),
                            };
                            let participant = p.role == "participant";
                            view! {
                                <header class="profile-head">
                                    <Avatar name=p.full_name.clone() class=if p.is_me { "avatar--xl avatar--you" } else { "avatar--xl" } />
                                    <div class="min0">
                                        <h1 class="profile-head__name">{p.full_name.clone()}</h1>
                                        <p class="t-2">{sub}</p>
                                        <p class="meta">{format!("{}, {}", p.program_name, p.org_name)}</p>
                                    </div>
                                    {participant.then(|| view! {
                                        <div class="profile-head__rank">
                                            <div class="stat"><span class="stat__label">{t(l, "home.place")}</span><span class="stat__value">{p.place.map(|x| x.to_string()).unwrap_or_else(|| "0".into())}<small>{format!(" / {}", p.people)}</small></span></div>
                                            <div class="stat"><span class="stat__label">{t(l, "rank.score")}</span><span class="stat__value">{p.b.as_ref().map(|b| num1(b.score)).unwrap_or_else(|| "0".into())}</span></div>
                                            <div class="stat"><span class="stat__label">{t(l, "home.modules")}</span><span class="stat__value">{p.modules_done.len()}</span></div>
                                        </div>
                                    })}
                                </header>
                                <div class="tabs mb-6" role="tablist" aria-label=t(l, "profile.sections")>
                                    <button class="tabs__tab" role="tab" type="button" aria-selected=move || (tab.get() == 0).to_string() on:click=move |_| tab.set(0)>{t(l, "profile.tab_main")}</button>
                                    <button class="tabs__tab" role="tab" type="button" aria-selected=move || (tab.get() == 1).to_string() on:click=move |_| tab.set(1)>{t(l, "profile.tasks")}<span class="tabs__count">{n_tasks}</span></button>
                                    {p.is_me.then(|| view! { <a class="tabs__tab" href="/settings">{t(l, "nav.settings")}</a> })}
                                </div>
                                <div role="tabpanel" hidden=move || tab.get() != 0>
                                    <div class="cols">
                                        <div class="stack">
                                            <section class="card" aria-labelledby="h-radar">
                                                <div class="card__head">
                                                    <h2 class="card__title" id="h-radar">{t(l, "profile.skills")}</h2>
                                                    <div class="chart-legend">
                                                        <span class="chart-legend__item"><i class="chart-legend__line"></i>{if p.is_me { t(l, "rank.you_cap") } else { t(l, "profile.this_person") }}</span>
                                                        <span class="chart-legend__item"><i class="chart-legend__line chart-legend__line--ref"></i>{t(l, "profile.median")}</span>
                                                    </div>
                                                </div>
                                                {if p.skills.is_empty() {
                                                    view! { <Empty icon="target" title=t(l, "profile.no_skills") /> }.into_any()
                                                } else {
                                                    view! {
                                                        <div class="radar-box" inner_html=radar></div>
                                                        <p class="meta ta-center mt-2">{t(l, "profile.radar_hint")}</p>
                                                    }.into_any()
                                                }}
                                            </section>
                                            <section class="card" aria-labelledby="h-badges">
                                                <div class="card__head"><h2 class="card__title" id="h-badges">{t(l, "profile.badges")}</h2></div>
                                                {if p.badges.is_empty() {
                                                    view! { <Empty icon="award" title=t(l, "profile.no_badges") /> }.into_any()
                                                } else {
                                                    view! {
                                                        <div class="gates gates--row">
                                                            {p.badges.iter().map(|b| {
                                                                let is_key = b.starts_with("badge.");
                                                                let label = if is_key { t(l, b).to_string() } else { b.clone() };
                                                                let when = if is_key { t(l, "profile.badge_earned") } else { t(l, "profile.gate_passed") };
                                                                view! {
                                                                    <div class="gate gate--passed">
                                                                        <span class="gate__mark"><Icon name=if is_key { "award" } else { "flag" } /></span>
                                                                        <span class="min0"><span class="gate__name">{label}</span><br /><span class="gate__when">{when}</span></span>
                                                                    </div>
                                                                }
                                                            }).collect_view()}
                                                        </div>
                                                    }.into_any()
                                                }}
                                            </section>
                                            <section class="card" aria-labelledby="h-mods">
                                                <div class="card__head"><h2 class="card__title" id="h-mods">{t(l, "profile.modules")}</h2><span class="card__sub mono">{format!("{xp_done} XP")}</span></div>
                                                {if p.modules_done.is_empty() {
                                                    view! { <Empty icon="map" title=t(l, "profile.no_modules") /> }.into_any()
                                                } else {
                                                    view! {
                                                        <div class="list">
                                                            {p.modules_done.iter().map(|m| view! {
                                                                <a class="list__row list__row--compact" href=format!("/modules/{}", m.id)>
                                                                    <span class="list__main">
                                                                        <span class="list__title list__title--sm">{m.title.clone()}</span>
                                                                        <span class="list__sub">{format!("{}, {}", m.track, m.at)}</span>
                                                                    </span>
                                                                    <span class="list__end mono t-2 fs-13">{format!("+{} XP", m.xp)}</span>
                                                                </a>
                                                            }).collect_view()}
                                                        </div>
                                                    }.into_any()
                                                }}
                                            </section>
                                        </div>
                                        <div class="stack">
                                            {p.b.clone().map(|b| view! {
                                                <section class="card" aria-labelledby="h-score">
                                                    <div class="card__head"><h2 class="card__title" id="h-score">{t(l, "profile.breakdown")}</h2><a class="btn btn--link btn--sm" href="/ranking">{t(l, "nav.ranking")}</a></div>
                                                    <ScoreBlock b=b w=p.weights />
                                                </section>
                                            })}
                                            {p.team.clone().map(|(id, name)| view! {
                                                <section class="card" aria-labelledby="h-tm">
                                                    <div class="card__head"><h2 class="card__title" id="h-tm">{name.clone()}</h2></div>
                                                    <a class="btn btn--secondary btn--block" href=format!("/teams/{id}")><Icon name="users" class="icon--16" />{t(l, "profile.open_team")}</a>
                                                </section>
                                            })}
                                        </div>
                                    </div>
                                </div>
                                <div role="tabpanel" hidden=move || tab.get() != 1>
                                    <section class="card"><TaskList rows=p.tasks.clone() /></section>
                                </div>
                            }
                                .into_any()
                        }
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

#[component]
pub fn SettingsView() -> impl IntoView {
    let l = use_lang();
    let me = expect_context::<MeRes>().0;
    let pw = ServerAction::<ChangePassword>::new();
    let prefs = ServerAction::<SetPrefs>::new();
    Effect::new(move |_| {
        if let Some(Ok(())) = prefs.value().get() {
            hard_go("/settings");
        }
    });
    view! {
        <AppFrame>
            <PageHead title=t(l, "settings.title") />
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    let m = me.await.ok().flatten().unwrap_or_default();
                    let role_key = format!("role.{}", m.role);
                    view! {
                        <div class="settings-grid">
                            <section class="card">
                                <div class="review-head">
                                    <Avatar name=m.full_name.clone() class="avatar--lg" />
                                    <div class="min0">
                                        <h2 class="card__title">{m.full_name.clone()}</h2>
                                        <p class="meta">{format!("@{}, {}", m.username, t(l, &role_key))}</p>
                                    </div>
                                </div>
                                <ActionForm action=prefs attr:class="settings">
                                    <div class="settings__row">
                                        <label class="field">
                                            <span class="field__label">{t(l, "settings.lang")}</span>
                                            <span class="select-wrap">
                                                <select class="select" name="lang">
                                                    <option value="az" selected=m.lang != "en">"Azərbaycan dili"</option>
                                                    <option value="en" selected=m.lang == "en">"English"</option>
                                                </select>
                                                <Icon name="chevron-down" class="icon--16" />
                                            </span>
                                        </label>
                                        <label class="field">
                                            <span class="field__label">{t(l, "settings.theme")}</span>
                                            <span class="select-wrap">
                                                <select class="select" name="theme">
                                                    <option value="light" selected=m.theme != "dark">{t(l, "settings.light")}</option>
                                                    <option value="dark" selected=m.theme == "dark">{t(l, "settings.dark")}</option>
                                                </select>
                                                <Icon name="chevron-down" class="icon--16" />
                                            </span>
                                        </label>
                                    </div>
                                    <ActionError value=prefs.value() />
                                    <div><button class="btn btn--primary" type="submit">{t(l, "common.save")}</button></div>
                                </ActionForm>
                            </section>
                            <section class="card">
                                <h2 class="card__title mb-4">{t(l, "settings.password")}</h2>
                                <ActionForm action=pw attr:class="settings">
                                    <div class="settings__row">
                                        <label class="field">
                                            <span class="field__label">{t(l, "settings.current")}</span>
                                            <input class="input" name="current" type="password" autocomplete="current-password" required />
                                        </label>
                                        <label class="field">
                                            <span class="field__label">{t(l, "settings.new")}</span>
                                            <input class="input" name="new_password" type="password" autocomplete="new-password" minlength="8" required />
                                            <span class="field__hint">{t(l, "settings.new_hint")}</span>
                                        </label>
                                    </div>
                                    <ActionError value=pw.value() />
                                    <ActionOk value=pw.value() key="settings.pw_changed" />
                                    <div><button class="btn btn--secondary" type="submit">{t(l, "settings.change")}</button></div>
                                </ActionForm>
                            </section>
                            <section class="card">
                                <h2 class="card__title mb-3">{t(l, "settings.session")}</h2>
                                <p class="t-2 fs-14 mb-4">{t(l, "settings.session_hint")}</p>
                                <form method="post" action="/logout"><button type="submit" class="btn btn--secondary"><Icon name="log-out" class="icon--16" />{t(l, "nav.logout")}</button></form>
                            </section>
                        </div>
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

#[component]
pub fn TeamView() -> impl IntoView {
    let l = use_lang();
    let params = use_params_map();
    let tid = move || params.read().get("id").and_then(|s| s.parse::<i64>().ok());
    let approve = ServerAction::<ApproveGate>::new();
    let data = Resource::new(
        move || (tid(), approve.version().get()),
        |(id, _)| get_team(id),
    );
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(tm) => {
                            let team_id = tm.id;
                            let can = tm.can_approve;
                            let mentors = if tm.mentors.is_empty() { t(l, "team.no_mentor").to_string() } else { tm.mentors.join(", ") };
                            let passed = tm.gates.iter().filter(|g| g.state == "approved").count();
                            view! {
                                <PageHead title=tm.name.clone() sub=tf(l, "team.sub", &[&mentors]) />
                                <div class="stats">
                                    <div class="card stat"><span class="stat__label">{t(l, "home.place")}</span><span class="stat__value">{tm.place.map(|p| p.to_string()).unwrap_or_else(|| "0".into())}</span><span class="stat__delta">{t(l, "team.place_hint")}</span></div>
                                    <div class="card stat"><span class="stat__label">{t(l, "rank.score")}</span><span class="stat__value">{tm.score.map(num1).unwrap_or_else(|| "0".into())}</span><span class="stat__delta">{t(l, "rank.team_rule")}</span></div>
                                    <div class="card stat"><span class="stat__label">{t(l, "team.progress")}</span><span class="stat__value">{pct(tm.progress)}</span><span class="stat__delta">{t(l, "team.progress_hint")}</span></div>
                                    <div class="card stat"><span class="stat__label">{t(l, "team.gates")}</span><span class="stat__value">{passed}<small>{format!(" / {}", tm.gates.len())}</small></span><span class="stat__delta">{t(l, "team.gates_hint")}</span></div>
                                </div>
                                <div class="cols">
                                    <div class="stack">
                                        <section class="card" aria-labelledby="h-gates">
                                            <div class="card__head"><h2 class="card__title" id="h-gates">{t(l, "team.gates")}</h2></div>
                                            {if tm.gates.is_empty() {
                                                view! { <Empty icon="flag" title=t(l, "team.no_gates") /> }.into_any()
                                            } else {
                                                view! {
                                                    <div class="gate-list">
                                                        {tm.gates.iter().map(|g| {
                                                            let gid = g.id;
                                                            let st = format!("gate.{}", g.state);
                                                            let cls = match g.state.as_str() { "approved" => "gate gate--passed", "ready" => "gate gate--next", _ => "gate" };
                                                            view! {
                                                                <div class="gate-block">
                                                                    <div class=cls>
                                                                        <span class="gate__mark"><Icon name="flag" /></span>
                                                                        <span class="min0"><span class="gate__name">{g.title.clone()}</span><br /><span class="gate__when">{t(l, &st)}{format!(", {}", pct(g.progress))}</span></span>
                                                                    </div>
                                                                    <ul class="topics reqs">
                                                                        {g.requirements.iter().map(|(r, ok)| view! {
                                                                            <li class=if *ok { "is-done" } else { "" }>
                                                                                <Icon name=if *ok { "circle-check-big" } else { "circle-dot" } class="icon--16" />
                                                                                <span>{r.clone()}</span>
                                                                            </li>
                                                                        }).collect_view()}
                                                                    </ul>
                                                                    {(can && g.state == "ready").then(|| view! {
                                                                        <div class="actions mt-3">
                                                                            <button class="btn btn--primary btn--sm" type="button"
                                                                                on:click=move |_| { approve.dispatch(ApproveGate { milestone_id: gid, team_id }); }>
                                                                                <Icon name="flag" class="icon--16" />{t(l, "team.approve")}
                                                                            </button>
                                                                        </div>
                                                                    })}
                                                                </div>
                                                            }
                                                        }).collect_view()}
                                                    </div>
                                                    <ActionError value=approve.value() />
                                                }.into_any()
                                            }}
                                        </section>
                                        <section class="card" aria-labelledby="h-ttasks">
                                            <div class="card__head"><h2 class="card__title" id="h-ttasks">{t(l, "team.tasks")}</h2></div>
                                            <TaskList rows=tm.tasks.clone() />
                                        </section>
                                    </div>
                                    <div class="stack">
                                        <section class="card" aria-labelledby="h-members">
                                            <div class="card__head"><h2 class="card__title" id="h-members">{t(l, "team.members")}</h2><span class="card__sub mono">{tm.members.len()}</span></div>
                                            {if tm.members.is_empty() {
                                                view! { <Empty icon="users" title=t(l, "team.no_members") /> }.into_any()
                                            } else {
                                                view! {
                                                    <div class="list">
                                                        {tm.members.iter().map(|m| view! {
                                                            <a class="list__row list__row--compact" href=format!("/u/{}", m.id)>
                                                                <Avatar name=m.name.clone() />
                                                                <span class="list__main">
                                                                    <span class="list__title list__title--sm">{m.name.clone()}</span>
                                                                    <span class="list__sub">{tf(l, "home.member_sub", &[&m.xp.to_string(), &m.modules_done.to_string()])}</span>
                                                                </span>
                                                                <span class="list__end mono t-2 fs-13">{num1(m.score)}</span>
                                                            </a>
                                                        }).collect_view()}
                                                    </div>
                                                }.into_any()
                                            }}
                                        </section>
                                    </div>
                                </div>
                            }
                                .into_any()
                        }
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn notice_icon(kind: &str) -> &'static str {
    match kind {
        "task_new" => "list-checks",
        "review_accepted" => "circle-check-big",
        "review_revise" => "rotate-ccw",
        "deadline" => "calendar-clock",
        "module_approved" | "module_back" => "map",
        "gate_passed" => "flag",
        _ => "bell",
    }
}

#[component]
pub fn NotificationsView() -> impl IntoView {
    let l = use_lang();
    let read = ServerAction::<MarkRead>::new();
    let data = Resource::new(move || read.version().get(), |_| get_notifications());
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(rows) => {
                            let unread = rows.iter().filter(|r| !r.read).count();
                            let sub = if unread == 0 { t(l, "notif.all_read").to_string() } else { tf(l, "notif.unread_n", &[&unread.to_string()]) };
                            view! {
                                <PageHead title=t(l, "nav.notifications") sub=sub>
                                    {(unread > 0).then(|| view! {
                                        <button class="btn btn--secondary" type="button" on:click=move |_| { read.dispatch(MarkRead { id: None }); }>
                                            <Icon name="check-check" class="icon--16" />{t(l, "notif.mark_all")}
                                        </button>
                                    })}
                                </PageHead>
                                <section class="card card--flush notif-card">
                                    {if rows.is_empty() {
                                        view! { <Empty icon="bell" title=t(l, "notif.empty") text=t(l, "notif.empty_text") /> }.into_any()
                                    } else {
                                        view! {
                                            <div class="list">
                                                {rows.into_iter().map(|n| {
                                                    let id = n.id;
                                                    let link = n.link.clone();
                                                    let key = format!("notif.{}", n.kind);
                                                    let time = n.kind == "deadline";
                                                    let is_read = n.read;
                                                    view! {
                                                        <a class=if n.read { "list__row notif" } else { "list__row notif notif--unread" } href=link
                                                            on:click=move |_| { if !is_read { read.dispatch(MarkRead { id: Some(id) }); } }>
                                                            <span class=if time { "notif__icon notif__icon--time" } else { "notif__icon" }><Icon name=notice_icon(&n.kind) /></span>
                                                            <span class="list__main">
                                                                <span class="list__title list__title--sm">{t(l, &key)}</span>
                                                                <span class="list__sub">{n.subject.clone()}</span>
                                                            </span>
                                                            <span class="list__end">
                                                                <span class="meta">{n.at.clone()}</span>
                                                                {(!n.read).then(|| view! { <span class="dot dot--accent" aria-label=t(l, "notif.new")></span> })}
                                                            </span>
                                                        </a>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }}
                                </section>
                                <ActionError value=read.value() />
                            }
                                .into_any()
                        }
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}
