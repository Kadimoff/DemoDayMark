//! Participant pages: home ("this week"), knowledge map, module, ranking.

use super::{
    human_dt, num1, pct, use_lang, ActionError, AppFrame, Avatar, Crumbs, Due, Empty, ErrorBox,
    Icon, Loading, PageHead, Ring, StatusBadge,
};
use crate::api::*;
use crate::i18n::{t, tf, Lang};
use crate::svg;
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use std::collections::HashMap;

/// Deadline text of a task row: "1 dekabr, 18:00" or "Son tarix yoxdur".
pub fn due_text(l: Lang, r: &TaskRow) -> String {
    match r.due_ts {
        Some(ts) => human_dt(l, ts),
        None => t(l, "task.no_due").to_string(),
    }
}

/// Tasks as list rows: title, kind, deadline chip and status.
#[component]
pub fn TaskList(
    rows: Vec<TaskRow>,
    #[prop(optional)] empty_key: Option<&'static str>,
) -> impl IntoView {
    let l = use_lang();
    if rows.is_empty() {
        return view! { <Empty icon="list-checks" title=t(l, empty_key.unwrap_or("tasks.empty")) /> }.into_any();
    }
    view! {
        <div class="list tasklist">
            {rows
                .into_iter()
                .map(|r| {
                    let owner_key = if r.owner_kind == "team" { "tasks.team_task" } else { "tasks.my_task" };
                    let due = due_text(l, &r);
                    let status = if r.overdue { "overdue".to_string() } else { r.status.clone() };
                    view! {
                        <a class="list__row" href=format!("/tasks/{}", r.id)>
                            <span class="list__main">
                                <span class="list__title">{r.title.clone()}</span>
                                <span class="list__sub">{t(l, owner_key)}</span>
                                <Due text=due soon=r.soon || r.overdue />
                            </span>
                            <span class="list__end">
                                {r.quality.map(|q| view! { <span class="mono t-2 score-chip">{pct(q)}</span> })}
                                <StatusBadge status=status />
                            </span>
                        </a>
                    }
                })
                .collect_view()}
        </div>
    }
    .into_any()
}

pub fn activity_dot(kind: &str) -> &'static str {
    match kind {
        "review_accepted" | "module_done" | "gate_approved" | "practical_ok" => {
            "timeline__dot--pos"
        }
        "review_revise" | "practical_back" | "quiz_failed" => "timeline__dot--neg",
        "submitted" | "task_created" | "practical_sent" | "task_started" => "timeline__dot--accent",
        _ => "",
    }
}

#[component]
pub fn ActivityList(rows: Vec<ActivityRow>) -> impl IntoView {
    let l = use_lang();
    if rows.is_empty() {
        return view! { <Empty icon="clock" title=t(l, "act.empty") /> }.into_any();
    }
    view! {
        <ol class="timeline">
            {rows
                .into_iter()
                .map(|a| {
                    let key = format!("act.{}", a.kind);
                    view! {
                        <li class="timeline__item">
                            <span class=format!("timeline__dot {}", activity_dot(&a.kind))></span>
                            <span class="timeline__body">
                                <span>
                                    <span class="t-strong">{a.who}</span>
                                    " "
                                    {t(l, &key)}
                                    {(!a.subject.is_empty()).then(|| format!(": {}", a.subject))}
                                </span>
                                <span class="timeline__when">{a.when}</span>
                            </span>
                        </li>
                    }
                })
                .collect_view()}
        </ol>
    }
    .into_any()
}

/// "Where the score comes from": stacked bar plus a legend with the rule of each part.
#[component]
pub fn ScoreBlock(b: Breakdown, w: Weights) -> impl IntoView {
    let l = use_lang();
    let parts = [
        (
            "rank.c_xp",
            b.xp_pts,
            "",
            tf(
                l,
                "rank.how_xp",
                &[&b.xp_earned.to_string(), &pct(b.xp_ratio)],
            ),
        ),
        (
            "rank.c_quality",
            b.quality_pts,
            "--2",
            tf(
                l,
                "rank.how_quality",
                &[&b.quality_n.to_string(), &pct(b.quality)],
            ),
        ),
        (
            "rank.c_on_time",
            b.on_time_pts,
            "--3",
            tf(
                l,
                "rank.how_on_time",
                &[&b.on_time_hits.to_string(), &b.on_time_n.to_string()],
            ),
        ),
    ];
    let dd = w.demoday > 0.0;
    view! {
        <div class="score-bar score-bar--block" role="img" aria-label=t(l, "profile.breakdown")>
            {parts.iter().map(|(_, v, m, _)| view! { <span class=format!("score-bar__part score-bar__part{m}") style=format!("--w:{:.2}", v.max(0.01))></span> }).collect_view()}
            {dd.then(|| view! { <span class="score-bar__part score-bar__part--rest" style=format!("--w:{:.2}", w.demoday * 100.0)></span> })}
            {(!dd && b.score < 100.0).then(|| view! { <span class="score-bar__part score-bar__part--empty" style=format!("--w:{:.2}", 100.0 - b.score)></span> })}
        </div>
        <div class="score-legend">
            {parts.into_iter().map(|(k, v, m, how)| view! {
                <div class="score-legend__row">
                    <i class=format!("score-legend__key score-legend__key{m}")></i>
                    <span>{t(l, k)}</span>
                    <span class="score-legend__val">{num1(v)}</span>
                    <span class="score-legend__how">{how}</span>
                </div>
            }).collect_view()}
            {dd.then(|| view! {
                <div class="score-legend__row">
                    <i class="score-legend__key score-legend__key--rest"></i>
                    <span>{t(l, "rank.c_demoday")}</span>
                    <span class="score-legend__val t-3">{num1(b.demoday_pts)}</span>
                    <span class="score-legend__how">{t(l, "rank.how_demoday")}</span>
                </div>
            })}
            <div class="score-legend__row score-legend__total">
                <i></i>
                <span>{t(l, "rank.total")}</span>
                <span class="score-legend__val">{num1(b.score)}</span>
            </div>
        </div>
    }
}

#[component]
pub fn HomeView() -> impl IntoView {
    let l = use_lang();
    let data = Resource::new(|| (), |_| get_home());
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(h) => home_body(l, h).into_any(),
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn home_body(l: Lang, h: HomeData) -> impl IntoView {
    let me_id = Some(h.user_id);
    let place = h.place.map(|p| p.to_string()).unwrap_or_else(|| "0".into());
    let team = h.team.clone();
    let members = h.team_members.clone();
    let gate = h.next_gate.clone();
    view! {
        <PageHead title=t(l, "home.title") sub=h.program_name.clone()>
            <a class="btn btn--secondary" href="/map"><Icon name="map" />{t(l, "home.open_map")}</a>
        </PageHead>
        <div class="stats stats--3">
            <div class="card stat">
                <span class="stat__label">{t(l, "home.score")}</span>
                <span class="stat__value">{num1(h.score)}</span>
                <span class="stat__delta">{tf(l, "home.xp_of", &[&h.xp.to_string(), &h.xp_total.to_string()])}</span>
            </div>
            <div class="card stat">
                <span class="stat__label">{t(l, "home.place")}</span>
                <span class="stat__value">{place}<small>{format!(" / {}", h.people)}</small></span>
                <span class="stat__delta">{t(l, "home.place_hint")}</span>
            </div>
            <div class="card stat">
                <span class="stat__label">{t(l, "home.modules")}</span>
                <span class="stat__value">{h.modules_done}<small>{format!(" / {}", h.modules_total)}</small></span>
                <span class="stat__delta">{t(l, "home.modules_hint")}</span>
            </div>
        </div>
        <div class="cols">
            <div class="stack">
                <section class="card" aria-labelledby="h-cur">
                    <div class="card__head">
                        <h2 class="card__title" id="h-cur">{t(l, "home.current_module")}</h2>
                        {h.current_module.as_ref().map(|m| view! { <span class="card__sub">{m.track.clone()}</span> })}
                    </div>
                    {match h.current_module.clone() {
                        Some(m) => {
                            let done = m.topics.iter().filter(|x| x.1).count();
                            let left = m.topics.len() - done;
                            let unlock = if m.unlocks.is_empty() {
                                tf(l, "home.focus_text_end", &[&done.to_string(), &left.to_string(), &m.xp.to_string()])
                            } else {
                                tf(l, "home.focus_text", &[&done.to_string(), &left.to_string(), &m.xp.to_string(), &m.unlocks.join(", ")])
                            };
                            view! {
                                <div class="focus">
                                    <div class="focus__ring"><Ring p=m.progress size=88 stroke=6 title=tf(l, "home.ring_title", &[&pct(m.progress)]) /></div>
                                    <div class="focus__body">
                                        <p class="focus__title">{m.title.clone()}</p>
                                        <p class="t-2">{unlock}</p>
                                    </div>
                                </div>
                                {(!m.topics.is_empty()).then(|| view! {
                                    <ul class="topics">
                                        {m.topics.iter().map(|(tt, d)| view! {
                                            <li class=if *d { "is-done" } else { "" }>
                                                <Icon name=if *d { "circle-check-big" } else { "circle-dot" } class="icon--16" />
                                                <span>{tt.clone()}</span>
                                            </li>
                                        }).collect_view()}
                                    </ul>
                                })}
                                <div class="actions">
                                    <a class="btn btn--primary" href=format!("/modules/{}", m.id)>{t(l, "home.continue")}<Icon name="arrow-right" class="icon--16" /></a>
                                </div>
                            }
                                .into_any()
                        }
                        None => view! { <Empty icon="circle-check-big" title=t(l, "home.all_done") /> }.into_any(),
                    }}
                </section>
                <section class="card" aria-labelledby="h-due">
                    <div class="card__head">
                        <h2 class="card__title" id="h-due">{t(l, "home.due_soon")}</h2>
                        <a class="btn btn--link btn--sm" href="/tasks">{t(l, "home.all_tasks")}</a>
                    </div>
                    <TaskList rows=h.due_soon.clone() empty_key="home.nothing_due" />
                </section>
            </div>
            <div class="stack">
                {match team {
                    Some((_, tname)) => view! {
                        <section class="card" aria-labelledby="h-team">
                            <div class="card__head">
                                <h2 class="card__title" id="h-team"><a href="/my-team">{tname.clone()}</a></h2>
                                {h.team_place.map(|p| view! { <span class="card__sub">{tf(l, "home.team_place", &[&p.to_string(), &h.teams_total.to_string()])}</span> })}
                            </div>
                            <div class="list">
                                {members.into_iter().map(|m| {
                                    let you = Some(m.id) == me_id;
                                    view! {
                                        <a class="list__row list__row--compact" href=format!("/u/{}", m.id)>
                                            <Avatar name=m.name.clone() class=if you { "avatar--you" } else { "" } />
                                            <span class="list__main">
                                                <span class="list__title list__title--sm">{m.name.clone()}</span>
                                                <span class="list__sub">{tf(l, "home.member_sub", &[&m.xp.to_string(), &m.modules_done.to_string()])}</span>
                                            </span>
                                            <span class="list__end mono t-2 fs-13">{num1(m.score)}</span>
                                        </a>
                                    }
                                }).collect_view()}
                            </div>
                            {gate.map(|g| view! {
                                <div class="card__foot">
                                    <div class=if g.state == "ready" { "gate gate--next" } else { "gate" }>
                                        <span class="gate__mark"><Icon name="flag" /></span>
                                        <span class="min0">
                                            <span class="gate__name">{tf(l, "home.next_gate", &[&g.title])}</span>
                                            <br />
                                            <span class="gate__when">{t(l, &format!("gate.{}", g.state))}{format!(", {}", pct(g.progress))}</span>
                                        </span>
                                    </div>
                                </div>
                            })}
                        </section>
                    }
                        .into_any(),
                    None => view! {
                        <section class="card"><Empty icon="users" title=t(l, "home.no_team") text=t(l, "home.no_team_text") /></section>
                    }
                        .into_any(),
                }}
                <section class="card" aria-labelledby="h-news">
                    <div class="card__head"><h2 class="card__title" id="h-news">{t(l, "home.team_news")}</h2></div>
                    <ActivityList rows=h.recent.clone() />
                </section>
            </div>
        </div>
    }
}

pub fn state_labels(l: Lang) -> HashMap<String, String> {
    ["done", "open", "in_progress", "pending", "locked"]
        .iter()
        .map(|s| (s.to_string(), t(l, &format!("st.{s}")).to_string()))
        .collect()
}

/// Find the `data-mid` of the node an event came from.
#[cfg(feature = "hydrate")]
fn node_id(ev: &leptos::ev::Event) -> Option<i64> {
    use leptos::wasm_bindgen::JsCast;
    let el = ev.target()?.dyn_into::<web_sys::Element>().ok()?;
    let node = el.closest("[data-mid]").ok()??;
    node.get_attribute("data-mid")?.parse().ok()
}

#[component]
pub fn MapView() -> impl IntoView {
    let l = use_lang();
    let data = Resource::new(|| (), |_| get_map());
    let list_view = RwSignal::new(false);
    let selected = RwSignal::new(None::<i64>);
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => map_body(l, d, list_view, selected).into_any(),
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn map_body(
    l: Lang,
    d: MapData,
    list_view: RwSignal<bool>,
    selected: RwSignal<Option<i64>>,
) -> impl IntoView {
    let done = d.modules.iter().filter(|m| m.state == "done").count();
    let sub = if d.personal {
        tf(
            l,
            "map.sub_personal",
            &[
                &done.to_string(),
                &d.modules.len().to_string(),
                &d.xp.to_string(),
            ],
        )
    } else {
        tf(
            l,
            "map.sub_staff",
            &[&d.modules.len().to_string(), &d.tracks.len().to_string()],
        )
    };
    let default_sel = d
        .modules
        .iter()
        .find(|m| m.state == "in_progress")
        .or_else(|| d.modules.iter().find(|m| m.state == "pending"))
        .or_else(|| d.modules.iter().find(|m| m.state == "open"))
        .or(d.modules.first())
        .map(|m| m.id);
    let labels = state_labels(l);
    let d2 = d.clone();
    let svg_html = move || {
        let txt = svg::MapText {
            label: t(l, "map.title"),
            xp: "XP",
            states: &labels,
        };
        svg::kmap(&d2, &txt, selected.get().or(default_sel), true)
    };
    let d3 = d.clone();
    let panel = move || {
        let id = selected.get().or(default_sel);
        id.and_then(|id| d3.modules.iter().find(|m| m.id == id).cloned())
            .map(|m| module_panel(l, &d3, m))
    };
    let tracks = d.tracks.clone();
    let modules = d.modules.clone();
    let edges = d.edges.clone();
    view! {
        <PageHead title=t(l, "map.title") sub=sub>
            <div class="seg" role="tablist" aria-label=t(l, "map.view")>
                <button class="seg__btn" role="tab" type="button" aria-selected=move || (!list_view.get()).to_string() on:click=move |_| list_view.set(false)>{t(l, "map.tab_map")}</button>
                <button class="seg__btn" role="tab" type="button" aria-selected=move || list_view.get().to_string() on:click=move |_| list_view.set(true)>{t(l, "map.tab_list")}</button>
            </div>
        </PageHead>
        <div class="map-layout">
            <div class="stack">
                <div hidden=move || list_view.get()>
                    <div class="map-tools">
                        <div class="kmap-legend">
                            <span class="kmap-legend__item"><i class="kmap-legend__swatch kmap-legend__swatch--done"></i>{t(l, "st.done")}</span>
                            <span class="kmap-legend__item"><i class="kmap-legend__swatch kmap-legend__swatch--current"></i>{t(l, "st.in_progress")}</span>
                            <span class="kmap-legend__item"><i class="kmap-legend__swatch kmap-legend__swatch--open"></i>{t(l, "st.open")}</span>
                            <span class="kmap-legend__item"><i class="kmap-legend__swatch kmap-legend__swatch--locked"></i>{t(l, "st.locked")}</span>
                        </div>
                        <span class="meta">{t(l, "map.flags_hint")}</span>
                    </div>
                    <div class="card map-card">
                        <div
                            class="kmap kmap--fit"
                            tabindex="0"
                            aria-label=t(l, "map.scroll_hint")
                            inner_html=svg_html
                            on:click=move |ev| {
                                #[cfg(feature = "hydrate")]
                                if let Some(id) = node_id(&ev) {
                                    ev.prevent_default();
                                    selected.set(Some(id));
                                }
                                #[cfg(not(feature = "hydrate"))]
                                let _ = ev;
                            }
                            on:keydown=move |ev| {
                                #[cfg(feature = "hydrate")]
                                if ev.key() == "Enter" || ev.key() == " " {
                                    if let Some(id) = node_id(&ev) {
                                        ev.prevent_default();
                                        selected.set(Some(id));
                                    }
                                }
                                #[cfg(not(feature = "hydrate"))]
                                let _ = ev;
                            }
                        ></div>
                    </div>
                </div>
                <div class="stack" hidden=move || !list_view.get()>
                    {tracks.into_iter().map(|tr| {
                        let mut ms: Vec<MapModule> = modules.iter().filter(|m| m.track_id == tr.id).cloned().collect();
                        ms.sort_by_key(|m| (m.x, m.y, m.id));
                        view! {
                            <section class="card">
                                <h2 class="section-title">{tr.name}</h2>
                                <RouteList modules=ms edges=edges.clone() />
                            </section>
                        }
                    }).collect_view()}
                </div>
            </div>
            <aside class="card map-side" aria-live="polite">{panel}</aside>
        </div>
    }
}

/// Vertical route of a track (the map as a list, also used on phones).
#[component]
pub fn RouteList(modules: Vec<MapModule>, edges: Vec<(i64, i64)>) -> impl IntoView {
    let l = use_lang();
    let n = modules.len();
    let _ = edges;
    view! {
        <ol class="route">
            {modules.iter().enumerate().map(|(i, m)| {
                let st = svg::map_state(&m.state);
                let next_locked = modules.get(i + 1).map(|x| x.state == "locked").unwrap_or(false);
                let cls = format!("route__step route__step--{}{}", if st == "review" { "current" } else { st }, if next_locked && i + 1 < n { " route__step--next-locked" } else { "" });
                let sub = match st {
                    "done" => t(l, "st.done").to_string(),
                    "current" => format!("{}, {}", t(l, "st.in_progress"), pct(m.progress)),
                    "review" => t(l, "st.pending").to_string(),
                    "locked" => t(l, "map.prereq_left").to_string(),
                    _ => t(l, "st.open").to_string(),
                };
                let node = match st {
                    "done" => view! { <span class="route__node"><Icon name="check" /></span> }.into_any(),
                    "locked" => view! { <span class="route__node"><Icon name="lock" /></span> }.into_any(),
                    "current" | "review" => view! { <span class="route__node"><Ring p=m.progress size=28 stroke=3 no_label=true /></span> }.into_any(),
                    _ => view! { <span class="route__node"><Icon name="chevron-right" /></span> }.into_any(),
                };
                let title = if st == "locked" {
                    view! { <span class="route__title">{m.title.clone()}</span> }.into_any()
                } else {
                    view! { <a class="route__title" href=format!("/modules/{}", m.id)>{m.title.clone()}</a> }.into_any()
                };
                view! {
                    <li class=cls>
                        {node}
                        <span class="route__text">{title}<span class="route__sub">{sub}</span></span>
                        <span class="route__end">{format!("{} XP", m.xp)}</span>
                    </li>
                }
            }).collect_view()}
        </ol>
    }
}

fn module_panel(l: Lang, d: &MapData, m: MapModule) -> impl IntoView {
    let track = d
        .tracks
        .iter()
        .find(|t| t.id == m.track_id)
        .map(|t| t.name.clone())
        .unwrap_or_default();
    let title_of = |id: i64| {
        d.modules
            .iter()
            .find(|x| x.id == id)
            .map(|x| x.title.clone())
            .unwrap_or_default()
    };
    let pre: Vec<String> = d
        .edges
        .iter()
        .filter(|e| e.0 == m.id)
        .map(|e| title_of(e.1))
        .collect();
    let opens: Vec<String> = d
        .edges
        .iter()
        .filter(|e| e.1 == m.id)
        .map(|e| title_of(e.0))
        .collect();
    let ck = format!("check.{}", m.check_kind);
    let locked = m.state == "locked";
    view! {
        <div class="panel-head">
            <Ring p=if m.state == "done" { 1.0 } else { m.progress } size=56 stroke=5 />
            <div class="min0">
                <p class="meta">{track}</p>
                <h2 class="card__title panel-title">{m.title.clone()}</h2>
            </div>
        </div>
        {(!m.summary.is_empty()).then(|| view! { <p class="t-2 fs-14">{m.summary.clone()}</p> })}
        <hr class="divider" />
        <dl class="kv">
            <dt>{t(l, "map.k_status")}</dt><dd><StatusBadge status=m.state.clone() /></dd>
            <dt>{t(l, "map.k_prereq")}</dt><dd>{if pre.is_empty() { t(l, "map.none").to_string() } else { pre.join(", ") }}</dd>
            <dt>{t(l, "map.k_check")}</dt><dd>{t(l, &ck)}</dd>
            <dt>{t(l, "map.k_opens")}</dt><dd>{if opens.is_empty() { t(l, "map.none").to_string() } else { opens.join(", ") }}</dd>
            <dt>{t(l, "map.k_reward")}</dt><dd class="mono">{format!("{} XP", m.xp)}</dd>
        </dl>
        <div class="actions">
            {if locked {
                view! { <p class="meta">{t(l, "module.locked")}</p> }.into_any()
            } else {
                view! { <a class="btn btn--primary" href=format!("/modules/{}", m.id)>{t(l, "map.open_module")}<Icon name="arrow-right" class="icon--16" /></a> }.into_any()
            }}
        </div>
    }
}

#[component]
pub fn ModuleView() -> impl IntoView {
    let l = use_lang();
    let params = use_params_map();
    let id = move || {
        params
            .read()
            .get("id")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0)
    };
    let mark = ServerAction::<MarkItem>::new();
    let complete = ServerAction::<CompleteModule>::new();
    let quiz = ServerAction::<SubmitQuiz>::new();
    let practical = ServerAction::<SubmitPractical>::new();
    let data = Resource::new(
        move || {
            (
                id(),
                mark.version().get(),
                complete.version().get(),
                quiz.version().get(),
                practical.version().get(),
            )
        },
        |(id, ..)| get_module(id),
    );
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(m) => module_body(l, m, mark, complete, quiz, practical).into_any(),
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn module_body(
    l: Lang,
    m: ModulePage,
    mark: ServerAction<MarkItem>,
    complete: ServerAction<CompleteModule>,
    quiz: ServerAction<SubmitQuiz>,
    practical: ServerAction<SubmitPractical>,
) -> impl IntoView {
    let can = m.can_act;
    let module_id = m.id;
    let learn_items: Vec<ItemDto> = m
        .items
        .iter()
        .filter(|i| i.kind == "topic" || i.kind == "material")
        .cloned()
        .collect();
    let quiz_items: Vec<ItemDto> = m
        .items
        .iter()
        .filter(|i| i.kind == "quiz")
        .cloned()
        .collect();
    let prac_items: Vec<ItemDto> = m
        .items
        .iter()
        .filter(|i| i.kind == "practical")
        .cloned()
        .collect();
    let answers = RwSignal::new(vec![None::<usize>; quiz_items.len()]);
    let all_marked = learn_items.iter().all(|i| i.marked);
    let marked_n = learn_items.iter().filter(|i| i.marked).count();
    let total_n = learn_items.len();
    let share = if total_n > 0 {
        marked_n as f64 / total_n as f64
    } else {
        0.0
    };
    let check_kind = m.check_kind.clone();
    let is_locked = m.state == "locked";
    let is_pending = m.state == "pending";
    let is_done = m.state == "done";
    let ck = format!("check.{}", m.check_kind);
    view! {
        <Crumbs items=vec![("/map".into(), t(l, "map.title").into()), (String::new(), m.track.clone())] />
        <div class="page-head">
            <div class="page-head__text">
                <h1 class="page-title">{m.title.clone()}</h1>
                {(!m.summary.is_empty()).then(|| view! { <p class="page-sub">{m.summary.clone()}</p> })}
                <div class="task-meta">
                    <StatusBadge status=m.state.clone() />
                    <span><Icon name="award" />{format!("{} XP", m.xp)}</span>
                    <span><Icon name="circle-check-big" />{t(l, &ck)}</span>
                </div>
            </div>
        </div>
        {is_locked.then(|| view! { <div class="notice"><Icon name="lock" /><p>{t(l, "module.locked")}</p></div> })}
        <div class="cols cols--side">
            <div class="stack">
                <section class="card" aria-labelledby="h-topics">
                    <div class="card__head">
                        <h2 class="card__title" id="h-topics">{t(l, "module.topics")}</h2>
                        <span class="card__sub mono">{format!("{marked_n} / {total_n}")}</span>
                    </div>
                    <div class="progress"><span class="progress__fill" style=format!("--p:{:.0}", share * 100.0)></span></div>
                    <ul class="items">
                        {learn_items.into_iter().map(|it| {
                            let item_id = it.id;
                            let kind_key = format!("item.{}", it.kind);
                            view! {
                                <li class=if it.marked { "item is-done" } else { "item" }>
                                    <label class="item__check">
                                        <input
                                            type="checkbox"
                                            checked=it.marked
                                            disabled=!can
                                            on:change=move |ev| {
                                                mark.dispatch(MarkItem { item_id, marked: event_target_checked(&ev) });
                                            }
                                        />
                                        <span class="item__title">{it.title.clone()}</span>
                                        <span class="badge">{t(l, &kind_key)}</span>
                                    </label>
                                    {(!it.body.is_empty()).then(|| view! { <p class="item__body">{it.body.clone()}</p> })}
                                    {it.url.clone().map(|u| view! {
                                        <a class="btn btn--link btn--sm item__link" href=u target="_blank" rel="noopener noreferrer"><Icon name="external-link" class="icon--16" />{t(l, "module.open_material")}</a>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                    <ActionError value=mark.value() />
                </section>
                <section class="card" aria-labelledby="h-check">
                    <div class="card__head"><h2 class="card__title" id="h-check">{t(l, "module.check")}</h2><span class="card__sub">{t(l, &ck)}</span></div>
                    {match check_kind.as_str() {
                        "quiz" => view! {
                            <p class="t-2 fs-14">{t(l, "module.quiz_hint")}</p>
                            {m.quiz_score.map(|s| view! { <p class="meta">{format!("{} {}", t(l, "module.last_score"), pct(s))}</p> })}
                            <form class="quiz" on:submit=move |ev| {
                                ev.prevent_default();
                                quiz.dispatch(SubmitQuiz { module_id, answers: answers.get_untracked() });
                            }>
                                {quiz_items.into_iter().enumerate().map(|(qi, q)| {
                                    let name = format!("q{}", q.id);
                                    view! {
                                        <fieldset class="q">
                                            <legend>{format!("{}. {}", qi + 1, q.title)}</legend>
                                            {q.options.iter().enumerate().map(|(oi, opt)| {
                                                let name = name.clone();
                                                view! {
                                                    <label class="check opt">
                                                        <input type="radio" name=name value=oi.to_string() disabled=!can
                                                            on:change=move |_| answers.update(|a| { if qi < a.len() { a[qi] = Some(oi); } }) />
                                                        <span>{opt.clone()}</span>
                                                    </label>
                                                }
                                            }).collect_view()}
                                        </fieldset>
                                    }
                                }).collect_view()}
                                <ActionError value=quiz.value() />
                                {move || quiz.value().get().and_then(|r| r.ok()).map(|s| view! {
                                    <p class={if s >= domain::map::QUIZ_PASS { "notice notice-ok" } else { "notice" }} role="status">
                                        {format!("{} {}. ", t(l, "module.score"), pct(s))}
                                        {if s >= domain::map::QUIZ_PASS { t(l, "module.passed") } else { t(l, "module.failed") }}
                                    </p>
                                })}
                                <div class="actions"><button class="btn btn--primary" type="submit" disabled=!can>{t(l, "module.send_quiz")}</button></div>
                            </form>
                        }.into_any(),
                        "practical" => view! {
                            {prac_items.into_iter().map(|p| view! {
                                <div class="practical">
                                    <p class="t-strong">{p.title.clone()}</p>
                                    <p class="t-2 fs-14">{p.body.clone()}</p>
                                </div>
                            }).collect_view()}
                            {m.practical_text.clone().map(|tx| view! {
                                <div class="rubric__comment">
                                    <p class="meta">{t(l, "module.your_answer")}</p>
                                    <p class="pre">{tx}</p>
                                    {m.practical_url.clone().map(|u| view! { <p><a class="t-accent wrap-any" href=u.clone() target="_blank" rel="noopener noreferrer">{u.clone()}</a></p> })}
                                </div>
                            })}
                            {is_pending.then(|| view! { <p class="meta">{t(l, "module.pending_hint")}</p> })}
                            {can.then(|| view! {
                                <ActionForm action=practical attr:class="submit-form">
                                    <input type="hidden" name="module_id" value=module_id.to_string() />
                                    <label class="field">
                                        <span class="field__label">{t(l, "module.practical_text")}</span>
                                        <textarea class="textarea" name="text" rows="4" required></textarea>
                                    </label>
                                    <label class="field">
                                        <span class="field__label">{t(l, "module.practical_url")}</span>
                                        <input class="input" name="url" type="url" inputmode="url" placeholder="https://" />
                                    </label>
                                    <ActionError value=practical.value() />
                                    <div><button class="btn btn--primary" type="submit"><Icon name="send" class="icon--16" />{t(l, "module.send_practical")}</button></div>
                                </ActionForm>
                            })}
                        }.into_any(),
                        _ => view! {
                            <p class="t-2 fs-14">{t(l, "module.none_hint")}</p>
                            <ActionError value=complete.value() />
                            <div class="actions">
                                <button class="btn btn--primary" type="button" disabled=!(can && all_marked)
                                    on:click=move |_| { complete.dispatch(CompleteModule { module_id }); }>
                                    {t(l, "module.finish")}
                                </button>
                            </div>
                        }.into_any(),
                    }}
                    {is_done.then(|| view! { <p class="notice notice-ok"><Icon name="check" />{t(l, "module.done_note")}</p> })}
                </section>
            </div>
            <div class="stack">
                <section class="card" aria-labelledby="h-about">
                    <div class="panel-head">
                        <Ring p=if is_done { 1.0 } else { share } size=56 stroke=5 />
                        <div class="min0"><p class="meta">{m.track.clone()}</p><h2 class="card__title" id="h-about">{t(l, "module.about")}</h2></div>
                    </div>
                    <dl class="kv">
                        <dt>{t(l, "map.k_prereq")}</dt>
                        <dd>
                            {if m.prereqs.is_empty() {
                                t(l, "map.none").into_any()
                            } else {
                                m.prereqs.iter().map(|(pid, title, done)| view! {
                                    <a class="chip-link" href=format!("/modules/{pid}")>{title.clone()}{done.then(|| view! { <Icon name="check" class="icon--16 t-accent" /> })}</a>
                                }).collect_view().into_any()
                            }}
                        </dd>
                        <dt>{t(l, "map.k_opens")}</dt>
                        <dd>{if m.unlocks.is_empty() { t(l, "map.none").to_string() } else { m.unlocks.iter().map(|u| u.1.clone()).collect::<Vec<_>>().join(", ") }}</dd>
                        <dt>{t(l, "map.k_reward")}</dt><dd class="mono">{format!("{} XP", m.xp)}</dd>
                    </dl>
                    {(!m.skills.is_empty()).then(|| view! {
                        <hr class="divider" />
                        <h3 class="section-title fs-14">{t(l, "module.skills")}</h3>
                        <ul class="skill-weights">
                            {m.skills.iter().map(|(n, w)| view! {
                                <li>
                                    <span>{n.clone()}</span>
                                    <span class="progress progress--thin"><span class="progress__fill" style=format!("--p:{:.0}", w * 100.0)></span></span>
                                    <span class="mono">{pct(*w)}</span>
                                </li>
                            }).collect_view()}
                        </ul>
                    })}
                </section>
            </div>
        </div>
    }
}

#[component]
pub fn RankingView() -> impl IntoView {
    let l = use_lang();
    let data = Resource::new(|| (), |_| get_ranking());
    let teams_tab = RwSignal::new(false);
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(r) => ranking_body(l, r, teams_tab).into_any(),
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn ranking_body(l: Lang, r: RankingData, teams_tab: RwSignal<bool>) -> impl IntoView {
    let w = r.weights;
    let sub = tf(
        l,
        "rank.sub",
        &[&r.people.len().to_string(), &r.teams.len().to_string()],
    );
    let mine =
        r.me.and_then(|me| r.people.iter().find(|p| p.id == me).cloned());
    let my_team = r
        .my_team
        .and_then(|tm| r.teams.iter().find(|p| p.id == tm).cloned());
    let sizes = r.team_sizes.clone();
    let n_people = r.people.len();
    let formula = format!(
        "{} = {:.0}% XP + {:.0}% {} + {:.0}% {}{}",
        t(l, "rank.score"),
        w.module_xp * 100.0,
        w.task_quality * 100.0,
        t(l, "rank.c_quality_short"),
        w.on_time * 100.0,
        t(l, "rank.c_on_time_short"),
        if w.demoday > 0.0 {
            format!(" + {:.0}% DemoDay", w.demoday * 100.0)
        } else {
            String::new()
        }
    );
    view! {
        <PageHead title=t(l, "rank.title") sub=sub>
            <div class="seg" role="tablist" aria-label=t(l, "rank.kind")>
                <button class="seg__btn" role="tab" type="button" aria-selected=move || (!teams_tab.get()).to_string() on:click=move |_| teams_tab.set(false)>{t(l, "rank.people")}</button>
                <button class="seg__btn" role="tab" type="button" aria-selected=move || teams_tab.get().to_string() on:click=move |_| teams_tab.set(true)>{t(l, "rank.teams")}</button>
            </div>
        </PageHead>
        <div class="cols cols--wide">
            <div class="min0">
                <div class="filters">
                    <span class="meta">{t(l, "rank.explain")}</span>
                    {r.can_export.then(|| view! {
                        <span class="page-actions">
                            <a class="btn btn--secondary btn--sm" href="/export/ranking.csv" download="ranking.csv" rel="external"><Icon name="download" class="icon--16" />"CSV"</a>
                            <a class="btn btn--secondary btn--sm" href="/export/ranking.xlsx" download="ranking.xlsx" rel="external"><Icon name="file-spreadsheet" class="icon--16" />"XLSX"</a>
                        </span>
                    })}
                </div>
                <div hidden=move || teams_tab.get()>
                    <RankTable rows=r.people.clone() highlight=r.me link="/u/" team=false sizes=vec![] />
                </div>
                <div hidden=move || !teams_tab.get()>
                    <RankTable rows=r.teams.clone() highlight=r.my_team link="/teams/" team=true sizes=sizes />
                    <p class="meta mt-3">{t(l, "rank.team_rule")}</p>
                </div>
            </div>
            <div class="stack">
                {mine.map(|p| view! {
                    <section class="card my-rank" aria-labelledby="h-me">
                        <div>
                            <h2 class="card__title" id="h-me">{t(l, "rank.your_place")}</h2>
                            <div class="my-rank__top">
                                <span class="my-rank__place">{p.place}</span>
                                <span class="t-2">{tf(l, "rank.of_people", &[&n_people.to_string(), &num1(p.b.score)])}</span>
                            </div>
                        </div>
                        <ScoreBlock b=p.b.clone() w=w />
                    </section>
                })}
                {my_team.map(|p| view! {
                    <section class="card my-rank" aria-labelledby="h-myteam">
                        <div>
                            <h2 class="card__title" id="h-myteam">{p.name.clone()}</h2>
                            <div class="my-rank__top">
                                <span class="my-rank__place">{p.place}</span>
                                <span class="t-2">{tf(l, "rank.of_teams", &[&num1(p.b.score)])}</span>
                            </div>
                        </div>
                    </section>
                })}
                <section class="card formula" aria-labelledby="h-how">
                    <h2 class="card__title t-1" id="h-how">{t(l, "profile.breakdown")}</h2>
                    <p><code>{formula}</code></p>
                    <p>{t(l, "rank.formula_1")}</p>
                    <p>{t(l, "rank.formula_2")}</p>
                    {r.public_url.clone().map(|u| view! {
                        <p><a class="btn btn--link btn--sm" href=u rel="external"><Icon name="globe" class="icon--16" />{t(l, "rank.public_link")}</a></p>
                    })}
                </section>
            </div>
        </div>
    }
}

#[component]
pub fn RankTable(
    rows: Vec<RankRow>,
    highlight: Option<i64>,
    link: &'static str,
    team: bool,
    sizes: Vec<(i64, usize)>,
) -> impl IntoView {
    let l = use_lang();
    if rows.is_empty() {
        return view! { <div class="card"><Empty icon="trophy" title=t(l, "rank.empty") /></div> }
            .into_any();
    }
    view! {
        <div class="card card--flush">
            <div class="table-wrap">
                <table class="table rank-table">
                    <thead>
                        <tr>
                            <th class="num col-place">{t(l, "rank.place")}</th>
                            <th>{if team { t(l, "common.team") } else { t(l, "role.participant") }}</th>
                            <th class="num col-wide">{t(l, "rank.c_xp")}</th>
                            <th class="num col-wide">{t(l, "rank.c_quality_short")}</th>
                            <th class="num col-wide">{t(l, "rank.c_on_time_short")}</th>
                            <th class="num">{t(l, "rank.total")}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {rows.into_iter().map(|r| {
                            let b = r.b.clone();
                            let mine = Some(r.id) == highlight;
                            let sub = if team {
                                let n = sizes.iter().find(|s| s.0 == r.id).map(|s| s.1).unwrap_or(0);
                                tf(l, "rank.members", &[&n.to_string()])
                            } else {
                                r.team.clone().unwrap_or_default()
                            };
                            view! {
                                <tr aria-current=mine.then_some("true")>
                                    <td class="num col-place">{r.place}</td>
                                    <td>
                                        <span class="who">
                                            <Avatar name=r.name.clone() team=team class=if mine { "avatar--you" } else { "" } />
                                            <span class="min0">
                                                <a class="who__name" href=format!("{link}{}", r.id)>{r.name.clone()}</a>
                                                {mine.then(|| view! { <span class="meta">{if team { format!(" {}", t(l, "rank.your_team")) } else { format!(" {}", t(l, "rank.you")) }}</span> })}
                                                <br />
                                                <span class="who__sub">{sub}</span>
                                                <span class="score-bar" aria-hidden="true">
                                                    <span class="score-bar__part" style=format!("--w:{:.2}", b.xp_pts.max(0.01))></span>
                                                    <span class="score-bar__part score-bar__part--2" style=format!("--w:{:.2}", b.quality_pts.max(0.01))></span>
                                                    <span class="score-bar__part score-bar__part--3" style=format!("--w:{:.2}", b.on_time_pts.max(0.01))></span>
                                                    <span class="score-bar__part score-bar__part--empty" style=format!("--w:{:.2}", (100.0 - b.score).max(0.01))></span>
                                                </span>
                                            </span>
                                        </span>
                                    </td>
                                    <td class="num col-wide">{num1(b.xp_pts)}</td>
                                    <td class="num col-wide">{num1(b.quality_pts)}</td>
                                    <td class="num col-wide">{num1(b.on_time_pts)}</td>
                                    <td class="num t-1 t-strong">{num1(b.score)}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
        </div>
    }
    .into_any()
}
