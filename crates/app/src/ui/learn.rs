//! Participant pages: home, knowledge map, module, ranking.

use super::{
    num1, pct, use_lang, ActionError, AppFrame, Bar, ErrorBox, Loading, PageHead, StatusBadge,
};
use crate::api::*;
use crate::i18n::{t, Lang};
use crate::svg;
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use std::collections::HashMap;

#[component]
pub fn TaskList(
    rows: Vec<TaskRow>,
    #[prop(optional)] empty_key: Option<&'static str>,
) -> impl IntoView {
    let l = use_lang();
    if rows.is_empty() {
        return view! { <p class="muted">{t(l, empty_key.unwrap_or("tasks.empty"))}</p> }
            .into_any();
    }
    view! {
        <ul class="list tasklist">
            {rows
                .into_iter()
                .map(|r| {
                    let owner_key = if r.owner_kind == "team" { "tasks.team_task" } else { "tasks.my_task" };
                    view! {
                        <li class={if r.overdue { "row overdue" } else { "row" }}>
                            <a class="row-main" href=format!("/tasks/{}", r.id)>
                                <span class="row-title">{r.title}</span>
                                <span class="row-meta muted">
                                    {t(l, owner_key)}
                                    {(!r.due.is_empty()).then(|| view! { <span>{format!(", {} {}", t(l, "tasks.due"), r.due)}</span> })}
                                </span>
                            </a>
                            <span class="row-side">
                                {r.overdue.then(|| view! { <span class="badge st-overdue">{t(l, "st.overdue")}</span> })}
                                <StatusBadge status=r.status />
                                {r.quality.map(|q| view! { <span class="score">{pct(q)}</span> })}
                            </span>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
        .into_any()
}

#[component]
pub fn ActivityList(rows: Vec<ActivityRow>) -> impl IntoView {
    let l = use_lang();
    if rows.is_empty() {
        return view! { <p class="muted">{t(l, "act.empty")}</p> }.into_any();
    }
    view! {
        <ul class="list activity">
            {rows
                .into_iter()
                .map(|a| {
                    let key = format!("act.{}", a.kind);
                    view! {
                        <li>
                            <span class="act-who">{a.who}</span>
                            " "
                            <span class="act-what">{t(l, &key)}</span>
                            {(!a.subject.is_empty()).then(|| view! { <span class="act-subj">{format!(": {}", a.subject)}</span> })}
                            <span class="act-when muted">{a.when}</span>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
        .into_any()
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
                        Ok(h) => {
                            let place = h
                                .place
                                .map(|p| format!("{p} / {}", h.people))
                                .unwrap_or_else(|| "0".into());
                            view! {
                                <PageHead title=t(l, "home.title") sub=h.program_name.clone() />
                                <div class="kpis">
                                    <div class="kpi">
                                        <span class="kpi-label">{t(l, "home.xp")}</span>
                                        <span class="kpi-value">{h.xp}</span>
                                        <span class="kpi-sub muted">{format!("{} {}", t(l, "common.of"), h.xp_total)}</span>
                                    </div>
                                    <div class="kpi">
                                        <span class="kpi-label">{t(l, "home.modules")}</span>
                                        <span class="kpi-value">{format!("{} / {}", h.modules_done, h.modules_total)}</span>
                                    </div>
                                    <div class="kpi">
                                        <span class="kpi-label">{t(l, "home.place")}</span>
                                        <span class="kpi-value">{place}</span>
                                        <span class="kpi-sub muted">{format!("{} {}", num1(h.score), t(l, "rank.points"))}</span>
                                    </div>
                                    <div class="kpi">
                                        <span class="kpi-label">{t(l, "common.team")}</span>
                                        <span class="kpi-value kpi-text">
                                            {match h.team.clone() {
                                                Some((_, n)) => view! { <a href="/team">{n}</a> }.into_any(),
                                                None => view! { <span class="muted">{t(l, "home.no_team")}</span> }.into_any(),
                                            }}
                                        </span>
                                    </div>
                                </div>
                                <div class="grid2">
                                    <section class="card">
                                        <h2>{t(l, "home.due_soon")}</h2>
                                        <TaskList rows=h.due_soon.clone() empty_key="home.nothing_due" />
                                        <p><a href="/tasks">{t(l, "home.all_tasks")}</a></p>
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "home.current_module")}</h2>
                                        {match h.current_module.clone() {
                                            Some(m) => view! {
                                                <div class="modcard">
                                                    <span class="muted small">{m.track}</span>
                                                    <h3><a href=format!("/modules/{}", m.id)>{m.title}</a></h3>
                                                    <p>
                                                        <StatusBadge status=m.state />
                                                        <span class="muted">{format!(" {} XP", m.xp)}</span>
                                                    </p>
                                                    <a class="btn btn-primary" href=format!("/modules/{}", m.id)>{t(l, "home.continue")}</a>
                                                </div>
                                            }
                                                .into_any(),
                                            None => view! { <p class="muted">{t(l, "home.all_done")}</p> }.into_any(),
                                        }}
                                        <p><a href="/map">{t(l, "home.open_map")}</a></p>
                                    </section>
                                </div>
                                <section class="card">
                                    <h2>{t(l, "home.team_news")}</h2>
                                    <ActivityList rows=h.recent.clone() />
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

fn state_labels(l: Lang) -> HashMap<String, String> {
    ["done", "open", "in_progress", "pending", "locked"]
        .iter()
        .map(|s| (s.to_string(), t(l, &format!("st.{s}")).to_string()))
        .collect()
}

#[component]
pub fn MapView() -> impl IntoView {
    let l = use_lang();
    let data = Resource::new(|| (), |_| get_map());
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => {
                            let svg = svg::map_svg(&d, &state_labels(l), "XP");
                            let sub = if d.personal {
                                format!("{} {} / {}", t(l, "map.your_xp"), d.xp, d.xp_total)
                            } else {
                                t(l, "map.overview").to_string()
                            };
                            let tracks = d.tracks.clone();
                            let modules = d.modules.clone();
                            view! {
                                <PageHead title=t(l, "map.title") sub=sub />
                                <div class="legend" aria-hidden="true">
                                    {["done", "in_progress", "pending", "open", "locked"]
                                        .into_iter()
                                        .map(|s| view! { <span class=format!("lg st-{s}")>{t(l, &format!("st.{s}"))}</span> })
                                        .collect_view()}
                                </div>
                                <div class="mapwrap card" inner_html=svg></div>
                                <div class="tracks">
                                    {tracks
                                        .into_iter()
                                        .map(|tr| {
                                            let ms: Vec<MapModule> = modules.iter().filter(|m| m.track_id == tr.id).cloned().collect();
                                            view! {
                                                <section class=format!("card track tr-{}", tr.color)>
                                                    <h2>{tr.name}</h2>
                                                    <ul class="list">
                                                        {ms
                                                            .into_iter()
                                                            .map(|m| {
                                                                let locked = m.state == "locked";
                                                                view! {
                                                                    <li class="row">
                                                                        {if locked {
                                                                            view! { <span class="row-main muted">{m.title}</span> }.into_any()
                                                                        } else {
                                                                            view! { <a class="row-main" href=format!("/modules/{}", m.id)>{m.title}</a> }.into_any()
                                                                        }}
                                                                        <span class="row-side">
                                                                            <span class="muted small">{format!("{} XP", m.xp)}</span>
                                                                            <StatusBadge status=m.state />
                                                                        </span>
                                                                    </li>
                                                                }
                                                            })
                                                            .collect_view()}
                                                    </ul>
                                                </section>
                                            }
                                        })
                                        .collect_view()}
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
    let n_q = quiz_items.len();
    let answers = RwSignal::new(vec![None::<usize>; n_q]);
    let all_marked = learn_items.iter().all(|i| i.marked);
    let marked_n = learn_items.iter().filter(|i| i.marked).count();
    let total_n = learn_items.len();
    let check_kind = m.check_kind.clone();
    let state = m.state.clone();
    let is_locked = m.state == "locked";
    let is_pending = m.state == "pending";
    let is_done = m.state == "done";
    view! {
        <p class="crumbs"><a href="/map">{t(l, "map.title")}</a>" / "<span>{m.track.clone()}</span></p>
        <PageHead title=m.title.clone() sub=m.summary.clone()>
            <StatusBadge status=state />
            <span class="muted">{format!(" {} XP", m.xp)}</span>
        </PageHead>
        {(!m.prereqs.is_empty()).then(|| view! {
            <p class="muted small">
                {t(l, "module.requires")}" "
                {m.prereqs.iter().map(|(pid, title, done)| view! {
                    <a class={if *done { "chip chip-done" } else { "chip" }} href=format!("/modules/{pid}")>{title.clone()}</a>
                }).collect_view()}
            </p>
        })}
        {is_locked.then(|| view! { <div class="notice">{t(l, "module.locked")}</div> })}
        <div class="grid2 grid-wide-left">
            <section class="card">
                <h2>{t(l, "module.topics")}</h2>
                <p class="muted small">{format!("{} {} / {}", t(l, "module.marked"), marked_n, total_n)}</p>
                <Bar value={if total_n > 0 { marked_n as f64 / total_n as f64 } else { 0.0 }} label=t(l, "module.topics") />
                <ul class="list items">
                    {learn_items.into_iter().map(|it| {
                        let item_id = it.id;
                        let kind_key = format!("item.{}", it.kind);
                        view! {
                            <li class="item">
                                <label class="check">
                                    <input
                                        type="checkbox"
                                        checked=it.marked
                                        disabled=!can
                                        on:change=move |ev| {
                                            mark.dispatch(MarkItem { item_id, marked: event_target_checked(&ev) });
                                        }
                                    />
                                    <span>
                                        <span class="item-title">{it.title.clone()}</span>
                                        <span class="badge badge-soft">{t(l, &kind_key)}</span>
                                    </span>
                                </label>
                                {(!it.body.is_empty()).then(|| view! { <p class="item-body">{it.body.clone()}</p> })}
                                {it.url.clone().map(|u| view! { <p><a href=u.clone() target="_blank" rel="noopener noreferrer">{t(l, "module.open_material")}</a></p> })}
                            </li>
                        }
                    }).collect_view()}
                </ul>
                <ActionError value=mark.value() />
            </section>
            <section class="card">
                <h2>{t(l, "module.check")}</h2>
                {match check_kind.as_str() {
                    "quiz" => view! {
                        <p class="muted">{t(l, "module.quiz_hint")}</p>
                        {m.quiz_score.map(|s| view! { <p>{format!("{} {}", t(l, "module.last_score"), pct(s))}</p> })}
                        <form class="form quiz" on:submit=move |ev| {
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
                                                <label class="opt">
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
                                    {format!("{} {}", t(l, "module.score"), pct(s))}
                                    " "
                                    {if s >= domain::map::QUIZ_PASS { t(l, "module.passed") } else { t(l, "module.failed") }}
                                </p>
                            })}
                            <button class="btn btn-primary" type="submit" disabled=!can>{t(l, "module.send_quiz")}</button>
                        </form>
                    }.into_any(),
                    "practical" => view! {
                        {prac_items.into_iter().map(|p| view! {
                            <div class="practical">
                                <h3>{p.title.clone()}</h3>
                                <p>{p.body.clone()}</p>
                            </div>
                        }).collect_view()}
                        {m.practical_text.clone().map(|tx| view! {
                            <div class="notice">
                                <p class="small muted">{t(l, "module.your_answer")}</p>
                                <p>{tx}</p>
                                {m.practical_url.clone().map(|u| view! { <p><a href=u.clone() target="_blank" rel="noopener noreferrer">{u.clone()}</a></p> })}
                            </div>
                        })}
                        {is_pending.then(|| view! { <p class="muted">{t(l, "module.pending_hint")}</p> })}
                        {can.then(|| view! {
                            <ActionForm action=practical attr:class="form">
                                <input type="hidden" name="module_id" value=module_id.to_string() />
                                <label class="field">
                                    <span>{t(l, "module.practical_text")}</span>
                                    <textarea name="text" rows="4" required></textarea>
                                </label>
                                <label class="field">
                                    <span>{t(l, "module.practical_url")}</span>
                                    <input name="url" type="url" placeholder="https://" />
                                </label>
                                <ActionError value=practical.value() />
                                <button class="btn btn-primary" type="submit">{t(l, "module.send_practical")}</button>
                            </ActionForm>
                        })}
                    }.into_any(),
                    _ => view! {
                        <p class="muted">{t(l, "module.none_hint")}</p>
                        <ActionError value=complete.value() />
                        <button class="btn btn-primary" type="button" disabled=!(can && all_marked)
                            on:click=move |_| { complete.dispatch(CompleteModule { module_id }); }>
                            {t(l, "module.finish")}
                        </button>
                    }.into_any(),
                }}
                {is_done.then(|| view! { <p class="notice notice-ok">{t(l, "module.done_note")}</p> })}
                {(!m.skills.is_empty()).then(|| view! {
                    <h3>{t(l, "module.skills")}</h3>
                    <ul class="chips">
                        {m.skills.iter().map(|(n, w)| view! { <li class="chip">{format!("{n} {}", pct(*w))}</li> }).collect_view()}
                    </ul>
                })}
            </section>
        </div>
    }
}

#[component]
pub fn RankingView() -> impl IntoView {
    let l = use_lang();
    let data = Resource::new(|| (), |_| get_ranking());
    let tab = RwSignal::new("people");
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(r) => {
                            let w = r.weights;
                            let formula = format!(
                                "{} = {:.0}% {} + {:.0}% {} + {:.0}% {}{}",
                                t(l, "rank.score"),
                                w.module_xp * 100.0, t(l, "rank.c_xp"),
                                w.task_quality * 100.0, t(l, "rank.c_quality"),
                                w.on_time * 100.0, t(l, "rank.c_on_time"),
                                if w.demoday > 0.0 { format!(" + {:.0}% DemoDay", w.demoday * 100.0) } else { String::new() }
                            );
                            let people = r.people.clone();
                            let teams = r.teams.clone();
                            let me = r.me;
                            let my_team = r.my_team;
                            view! {
                                <PageHead title=t(l, "rank.title") sub=formula>
                                    <div class="tabs" role="tablist">
                                        <button role="tab" type="button" aria-selected=move || (tab.get() == "people").to_string()
                                            on:click=move |_| tab.set("people")>{t(l, "rank.people")}</button>
                                        <button role="tab" type="button" aria-selected=move || (tab.get() == "teams").to_string()
                                            on:click=move |_| tab.set("teams")>{t(l, "rank.teams")}</button>
                                    </div>
                                </PageHead>
                                <p class="muted small">{t(l, "rank.explain")}</p>
                                <div class="card tablecard" class:hidden=move || tab.get() != "people">
                                    <RankTable rows=people highlight=me link="/u/" show_team=true />
                                </div>
                                <div class="card tablecard" class:hidden=move || tab.get() != "teams">
                                    <RankTable rows=teams highlight=my_team link="/teams/" show_team=false />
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
pub fn RankTable(
    rows: Vec<RankRow>,
    highlight: Option<i64>,
    link: &'static str,
    show_team: bool,
) -> impl IntoView {
    let l = use_lang();
    view! {
        <div class="tablescroll">
            <table class="table rank">
                <thead>
                    <tr>
                        <th scope="col">"#"</th>
                        <th scope="col">{t(l, "rank.name")}</th>
                        <th scope="col" class="num">{t(l, "rank.score")}</th>
                        <th scope="col" class="num">{t(l, "rank.c_xp")}</th>
                        <th scope="col" class="num">{t(l, "rank.c_quality")}</th>
                        <th scope="col" class="num">{t(l, "rank.c_on_time")}</th>
                    </tr>
                </thead>
                <tbody>
                    {rows
                        .into_iter()
                        .map(|r| {
                            let b = r.b.clone();
                            let mine = Some(r.id) == highlight;
                            view! {
                                <tr class:me=mine>
                                    <td class="place">{r.place}</td>
                                    <th scope="row">
                                        <a href=format!("{link}{}", r.id)>{r.name.clone()}</a>
                                        {(show_team).then(|| r.team.clone().map(|tm| view! { <span class="muted small block">{tm}</span> }))}
                                    </th>
                                    <td class="num strong">{num1(b.score)}</td>
                                    <td class="num">
                                        <span class="block">{format!("{} XP", b.xp_earned)}</span>
                                        <span class="muted small">{format!("+{}", num1(b.xp_pts))}</span>
                                    </td>
                                    <td class="num">
                                        <span class="block">{if b.quality_n > 0 { pct(b.quality) } else { "0%".into() }}</span>
                                        <span class="muted small">{format!("+{}", num1(b.quality_pts))}</span>
                                    </td>
                                    <td class="num">
                                        <span class="block">{format!("{}/{}", b.on_time_hits, b.on_time_n)}</span>
                                        <span class="muted small">{format!("+{}", num1(b.on_time_pts))}</span>
                                    </td>
                                </tr>
                            }
                        })
                        .collect_view()}
                </tbody>
            </table>
        </div>
    }
}
