//! Profile, settings and team pages.

use super::learn::TaskList;
use super::{
    hard_go, num1, pct, use_lang, ActionError, AppFrame, Bar, ErrorBox, Loading, MeRes, PageHead,
    StatusBadge,
};
use crate::api::*;
use crate::i18n::t;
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
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(p) => {
                            let initials: String = p
                                .full_name
                                .split_whitespace()
                                .filter_map(|w| w.chars().next())
                                .take(2)
                                .collect();
                            let radar = svg::radar_svg(&p.skills);
                            let role_key = format!("role.{}", p.role);
                            let place = p.place.map(|x| format!("{x} / {}", p.people));
                            view! {
                                <section class="card profile-head">
                                    <div class="avatar" aria-hidden="true">{initials}</div>
                                    <div class="ph-main">
                                        <h1>{p.full_name.clone()}</h1>
                                        <p class="muted">
                                            {format!("@{}", p.username)}", "{t(l, &role_key)}", "{p.org_name.clone()}
                                        </p>
                                        <p>
                                            {p.team.clone().map(|(id, n)| view! {
                                                <a class="chip" href=format!("/teams/{id}")>{format!("{}: {n}", t(l, "common.team"))}</a>
                                            })}
                                            <span class="chip">{p.program_name.clone()}</span>
                                        </p>
                                    </div>
                                    <div class="ph-side">
                                        {place.map(|pl| view! {
                                            <div class="kpi">
                                                <span class="kpi-label">{t(l, "home.place")}</span>
                                                <span class="kpi-value">{pl}</span>
                                            </div>
                                        })}
                                        {p.b.clone().map(|b| view! {
                                            <div class="kpi">
                                                <span class="kpi-label">{t(l, "rank.score")}</span>
                                                <span class="kpi-value">{num1(b.score)}</span>
                                                <span class="kpi-sub muted">{format!("{} XP", b.xp_earned)}</span>
                                            </div>
                                        })}
                                        {p.is_me.then(|| view! { <a class="btn btn-small" href="/settings">{t(l, "nav.settings")}</a> })}
                                    </div>
                                </section>
                                <div class="grid2">
                                    <section class="card">
                                        <h2>{t(l, "profile.skills")}</h2>
                                        {if p.skills.is_empty() {
                                            view! { <p class="muted">{t(l, "profile.no_skills")}</p> }.into_any()
                                        } else {
                                            view! {
                                                <div class="radarwrap" inner_html=radar></div>
                                                <ul class="list skills-list">
                                                    {p.skills.iter().map(|s| view! {
                                                        <li class="row"><span class="row-main">{s.name.clone()}</span><span class="row-side"><Bar value=s.value / 100.0 label=s.name.clone() /><span class="num small">{format!("{:.0}", s.value)}</span></span></li>
                                                    }).collect_view()}
                                                </ul>
                                            }.into_any()
                                        }}
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "profile.badges")}</h2>
                                        {if p.badges.is_empty() {
                                            view! { <p class="muted">{t(l, "profile.no_badges")}</p> }.into_any()
                                        } else {
                                            view! {
                                                <ul class="badges">
                                                    {p.badges.iter().map(|b| {
                                                        let label = if b.starts_with("badge.") { t(l, b).to_string() } else { b.clone() };
                                                        view! { <li class="badge-item"><span class="badge-dot" aria-hidden="true"></span>{label}</li> }
                                                    }).collect_view()}
                                                </ul>
                                            }.into_any()
                                        }}
                                        {p.b.clone().map(|b| view! {
                                            <h3>{t(l, "profile.breakdown")}</h3>
                                            <ul class="scores">
                                                <li><span>{t(l, "rank.c_xp")}</span><span class="num">{format!("{} ({})", num1(b.xp_pts), pct(b.xp_ratio))}</span></li>
                                                <li><span>{t(l, "rank.c_quality")}</span><span class="num">{format!("{} ({})", num1(b.quality_pts), pct(b.quality))}</span></li>
                                                <li><span>{t(l, "rank.c_on_time")}</span><span class="num">{format!("{} ({}/{})", num1(b.on_time_pts), b.on_time_hits, b.on_time_n)}</span></li>
                                            </ul>
                                        })}
                                    </section>
                                </div>
                                <div class="grid2">
                                    <section class="card">
                                        <h2>{t(l, "profile.modules")}</h2>
                                        {if p.modules_done.is_empty() {
                                            view! { <p class="muted">{t(l, "profile.no_modules")}</p> }.into_any()
                                        } else {
                                            view! {
                                                <ul class="list">
                                                    {p.modules_done.iter().map(|m| view! {
                                                        <li class="row">
                                                            <a class="row-main" href=format!("/modules/{}", m.id)>
                                                                <span class="row-title">{m.title.clone()}</span>
                                                                <span class="row-meta muted">{format!("{}, {}", m.track, m.at)}</span>
                                                            </a>
                                                            <span class="row-side small">{format!("+{} XP", m.xp)}</span>
                                                        </li>
                                                    }).collect_view()}
                                                </ul>
                                            }.into_any()
                                        }}
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "profile.tasks")}</h2>
                                        <TaskList rows=p.tasks.clone() />
                                    </section>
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
            <div class="grid2">
                <section class="card">
                    <h2>{t(l, "settings.prefs")}</h2>
                    <Suspense fallback=|| view! { <Loading /> }>
                        {move || Suspend::new(async move {
                            let m = me.await.ok().flatten().unwrap_or_default();
                            view! {
                                <ActionForm action=prefs attr:class="form">
                                    <label class="field">
                                        <span>{t(l, "settings.lang")}</span>
                                        <select name="lang">
                                            <option value="az" selected=m.lang != "en">"Azərbaycanca"</option>
                                            <option value="en" selected=m.lang == "en">"English"</option>
                                        </select>
                                    </label>
                                    <label class="field">
                                        <span>{t(l, "settings.theme")}</span>
                                        <select name="theme">
                                            <option value="light" selected=m.theme != "dark">{t(l, "settings.light")}</option>
                                            <option value="dark" selected=m.theme == "dark">{t(l, "settings.dark")}</option>
                                        </select>
                                    </label>
                                    <ActionError value=prefs.value() />
                                    <button class="btn btn-primary" type="submit">{t(l, "common.save")}</button>
                                </ActionForm>
                            }
                        })}
                    </Suspense>
                </section>
                <section class="card">
                    <h2>{t(l, "settings.password")}</h2>
                    <ActionForm action=pw attr:class="form">
                        <label class="field">
                            <span>{t(l, "settings.current")}</span>
                            <input name="current" type="password" autocomplete="current-password" required />
                        </label>
                        <label class="field">
                            <span>{t(l, "settings.new")}</span>
                            <input name="new_password" type="password" autocomplete="new-password" minlength="8" required />
                        </label>
                        <ActionError value=pw.value() />
                        {move || matches!(pw.value().get(), Some(Ok(()))).then(|| view! { <p class="notice notice-ok" role="status">{t(l, "settings.pw_changed")}</p> })}
                        <button class="btn btn-primary" type="submit">{t(l, "settings.change")}</button>
                    </ActionForm>
                </section>
            </div>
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
                            let sub = format!(
                                "{} {}{}",
                                t(l, "team.progress"),
                                pct(tm.progress),
                                tm.place.map(|p| format!(", {} {p}", t(l, "home.place"))).unwrap_or_default()
                            );
                            let can = tm.can_approve;
                            view! {
                                <PageHead title=tm.name.clone() sub=sub>
                                    {tm.score.map(|s| view! { <span class="kpi-inline">{format!("{} {}", num1(s), t(l, "rank.points"))}</span> })}
                                </PageHead>
                                <Bar value=tm.progress label=t(l, "team.progress") />
                                <div class="grid2">
                                    <section class="card">
                                        <h2>{t(l, "team.members")}</h2>
                                        <ul class="list">
                                            {tm.members.iter().map(|m| view! {
                                                <li class="row">
                                                    <a class="row-main" href=format!("/u/{}", m.id)>{m.name.clone()}</a>
                                                    <span class="row-side small">{format!("{} XP, {} {}", m.xp, m.modules_done, t(l, "team.modules_short"))}</span>
                                                </li>
                                            }).collect_view()}
                                        </ul>
                                        <p class="muted small">{format!("{}: {}", t(l, "team.mentors"), if tm.mentors.is_empty() { "0".to_string() } else { tm.mentors.join(", ") })}</p>
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "team.gates")}</h2>
                                        {if tm.gates.is_empty() {
                                            view! { <p class="muted">{t(l, "team.no_gates")}</p> }.into_any()
                                        } else {
                                            view! {
                                                <ol class="gates">
                                                    {tm.gates.iter().map(|g| {
                                                        let gid = g.id;
                                                        let st = format!("gate.{}", g.state);
                                                        view! {
                                                            <li class=format!("gate gate-{}", g.state)>
                                                                <div class="gate-head">
                                                                    <strong>{g.title.clone()}</strong>
                                                                    <span class=format!("badge gs-{}", g.state)>{t(l, &st)}</span>
                                                                </div>
                                                                <Bar value=g.progress label=g.title.clone() />
                                                                <ul class="reqs">
                                                                    {g.requirements.iter().map(|(r, ok)| view! {
                                                                        <li class:ok=*ok>{if *ok { "[x] " } else { "[ ] " }}{r.clone()}</li>
                                                                    }).collect_view()}
                                                                </ul>
                                                                {(can && g.state == "ready").then(|| view! {
                                                                    <button class="btn btn-small btn-primary" type="button"
                                                                        on:click=move |_| { approve.dispatch(ApproveGate { milestone_id: gid, team_id }); }>
                                                                        {t(l, "team.approve")}
                                                                    </button>
                                                                })}
                                                            </li>
                                                        }
                                                    }).collect_view()}
                                                </ol>
                                                <ActionError value=approve.value() />
                                            }.into_any()
                                        }}
                                    </section>
                                </div>
                                <section class="card">
                                    <h2>{t(l, "team.tasks")}</h2>
                                    <TaskList rows=tm.tasks.clone() />
                                </section>
                            }
                                .into_any()
                        }
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

#[allow(dead_code)]
fn _status(s: String) -> impl IntoView {
    view! { <StatusBadge status=s /> }
}
