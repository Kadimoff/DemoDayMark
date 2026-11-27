//! Coordinator pages: dashboard, programmes. Map editor in `editor.rs`,
//! tasks and rubrics in `tasks_admin.rs`, people in `people.rs`, root in `root.rs`.

use super::learn::ActivityList;
use super::{
    hard_go, pct, use_lang, ActionError, ActionOk, AppFrame, Avatar, Empty, ErrorBox, Icon,
    Loading, PageHead,
};
use crate::api::*;
use crate::i18n::{t, tf, Lang};
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;

pub use super::editor::MapEditorView;
pub use super::people::PeopleView;
pub use super::root::RootView;
pub use super::tasks_admin::TasksAdminView;

const HEAT: [&str; 5] = ["heat.0", "heat.1", "heat.2", "heat.3", "heat.4"];

#[component]
pub fn DashboardView() -> impl IntoView {
    let l = use_lang();
    let data = Resource::new(|| (), |_| get_dashboard());
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => dashboard_body(l, d).into_any(),
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn heatmap(l: Lang, d: &Dashboard) -> impl IntoView {
    // group consecutive columns by track
    let mut groups: Vec<(String, usize)> = Vec::new();
    for c in &d.heat_cols {
        match groups.last_mut() {
            Some(g) if g.0 == c.2 => g.1 += 1,
            _ => groups.push((c.2.clone(), 1)),
        }
    }
    let mut idx_in_track = Vec::new();
    let mut cur = String::new();
    let mut k = 0;
    for c in &d.heat_cols {
        if c.2 != cur {
            cur = c.2.clone();
            k = 0;
        }
        k += 1;
        idx_in_track.push(k);
    }
    let cols = d.heat_cols.clone();
    view! {
        <div class="heat" tabindex="0" aria-label=t(l, "dash.heatmap")>
            <table class="heat__table">
                <thead>
                    <tr class="heat__track">
                        <th></th>
                        {groups.into_iter().map(|(name, n)| view! {
                            <th colspan=n.to_string() scope="colgroup" title=name.clone()><span class="heat__trk">{name.clone()}</span></th>
                        }).collect_view()}
                    </tr>
                    <tr>
                        <th></th>
                        {cols.iter().zip(idx_in_track).map(|(c, i)| view! { <th scope="col" title=c.1.clone()>{i}</th> }).collect_view()}
                    </tr>
                </thead>
                <tbody>
                    {d.heat_rows.iter().map(|(tid, name, vals)| {
                        let name = name.clone();
                        view! {
                            <tr>
                                <th scope="row"><a href=format!("/teams/{tid}")>{name.clone()}</a></th>
                                {vals.iter().zip(cols.iter()).map(|(v, c)| {
                                    let lv = (*v as usize).min(4);
                                    view! { <td class="heat__cell" data-v=lv.to_string() title=format!("{name}, {}: {}", c.1, t(l, HEAT[lv]))></td> }
                                }).collect_view()}
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
        </div>
    }
}

fn dashboard_body(l: Lang, d: Dashboard) -> impl IntoView {
    let wait = if d.oldest_wait_h >= 48 {
        tf(l, "review.days", &[&(d.oldest_wait_h / 24).to_string()])
    } else {
        tf(l, "review.hours", &[&d.oldest_wait_h.to_string()])
    };
    let risks = d.at_risk.clone();
    let n_risk = risks.len();
    view! {
        <PageHead title=t(l, "dash.title") sub=d.program_name.clone()>
            <a class="btn btn--secondary" href="/export/tasks.xlsx" download="task-results.xlsx" rel="external"><Icon name="download" class="icon--16" />{t(l, "dash.export")}</a>
            <a class="btn btn--primary" href="/admin/tasks?new=1"><Icon name="plus" class="icon--16" />{t(l, "tadmin.create")}</a>
        </PageHead>
        <div class="stats">
            <div class="card stat"><span class="stat__label">{t(l, "dash.participants")}</span><span class="stat__value">{d.participants}</span><span class="stat__delta">{tf(l, "dash.people_sub", &[&d.teams.to_string(), &d.mentors.to_string()])}</span></div>
            <div class="card stat"><span class="stat__label">{t(l, "dash.avg_progress")}</span><span class="stat__value">{pct(d.avg_progress)}</span><span class="stat__delta">{tf(l, "dash.modules_sub", &[&d.modules.to_string()])}</span></div>
            <div class="card stat"><span class="stat__label">{t(l, "dash.waiting")}</span><span class="stat__value">{d.waiting_reviews}</span><span class="stat__delta">{if d.waiting_reviews > 0 { tf(l, "dash.oldest", &[&wait]) } else { t(l, "dash.queue_empty").to_string() }}</span></div>
            <div class="card stat"><span class="stat__label">{t(l, "dash.overdue")}</span><span class={if d.overdue > 0 { "stat__value t-time" } else { "stat__value" }}>{d.overdue}</span><span class="stat__delta">{tf(l, "dash.tasks_sub", &[&d.tasks.to_string()])}</span></div>
        </div>
        <div class="dash-grid">
            <div class="stack">
                <section class="card" aria-labelledby="h-heat">
                    <div class="card__head">
                        <div><h2 class="card__title" id="h-heat">{t(l, "dash.heatmap")}</h2><p class="card__sub">{t(l, "dash.heatmap_hint")}</p></div>
                    </div>
                    {if d.heat_rows.is_empty() || d.heat_cols.is_empty() {
                        view! { <Empty icon="layout-dashboard" title=t(l, "dash.heat_empty") /> }.into_any()
                    } else {
                        view! {
                            {heatmap(l, &d)}
                            <div class="heat-legend mt-4">
                                <span>{t(l, "heat.0")}</span>
                                <span class="heat-legend__scale" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>
                                <span>{t(l, "heat.4")}</span>
                                <span class="meta">{t(l, "dash.heat_levels")}</span>
                            </div>
                        }.into_any()
                    }}
                </section>
                <section class="card" aria-labelledby="h-act">
                    <div class="card__head"><h2 class="card__title" id="h-act">{t(l, "dash.recent")}</h2></div>
                    <ActivityList rows=d.recent.clone() />
                </section>
            </div>
            <div class="stack">
                <section class="card" aria-labelledby="h-risk">
                    <div class="card__head"><h2 class="card__title" id="h-risk">{t(l, "dash.at_risk")}</h2><span class="card__sub mono">{n_risk}</span></div>
                    {if risks.is_empty() {
                        view! { <Empty icon="circle-check-big" title=t(l, "dash.no_risk") /> }.into_any()
                    } else {
                        view! {
                            <div class="risk-list">
                                {risks.into_iter().take(8).map(|r| {
                                    let href = if r.kind == "team" { format!("/teams/{}", r.id) } else { format!("/u/{}", r.id) };
                                    let why = if r.reason == "risk.overdue" {
                                        tf(l, "risk.overdue_n", &[&r.detail])
                                    } else if r.detail.is_empty() {
                                        t(l, "risk.never").to_string()
                                    } else {
                                        tf(l, "risk.inactive_since", &[&r.detail])
                                    };
                                    view! {
                                        <div class="risk">
                                            <Avatar name=r.name.clone() team=r.kind == "team" />
                                            <span class="min0">
                                                <a class="list__title list__title--sm" href=href.clone()>{r.name.clone()}</a>
                                                <br />
                                                <span class="t-time fs-13">{why}</span>
                                            </span>
                                            <a class="btn btn--ghost btn--sm" href=href>{t(l, "dash.open")}</a>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                </section>
                <section class="card" aria-labelledby="h-quick">
                    <h2 class="card__title mb-3" id="h-quick">{t(l, "dash.quick")}</h2>
                    <div class="quick">
                        <a class="btn btn--ghost" href="/admin/people#gates"><Icon name="flag" />{t(l, "dash.q_gates")}{(d.gates_ready > 0).then(|| view! { <span class="nav__count">{d.gates_ready}</span> })}</a>
                        <a class="btn btn--ghost" href="/admin/people#teams"><Icon name="users-round" />{t(l, "dash.q_mentor")}</a>
                        <a class="btn btn--ghost" href="/admin/people#invites"><Icon name="qr-code" />{t(l, "dash.q_invite")}</a>
                        <a class="btn btn--ghost" href="/admin/programs#weights"><Icon name="sliders-horizontal" />{t(l, "prog.weights")}</a>
                        <a class="btn btn--ghost" href="/admin/map"><Icon name="map" />{t(l, "nav.map_editor")}</a>
                    </div>
                </section>
                <section class="card" aria-labelledby="h-exp">
                    <h2 class="card__title mb-3" id="h-exp">{t(l, "dash.exports")}</h2>
                    <div class="quick">
                        <a class="btn btn--ghost" href="/export/ranking.xlsx" download="ranking.xlsx" rel="external"><Icon name="file-spreadsheet" />{t(l, "dash.exp_rank_xlsx")}</a>
                        <a class="btn btn--ghost" href="/export/ranking.csv" download="ranking.csv" rel="external"><Icon name="download" />{t(l, "dash.exp_rank_csv")}</a>
                        <a class="btn btn--ghost" href="/export/tasks.xlsx" download="task-results.xlsx" rel="external"><Icon name="file-spreadsheet" />{t(l, "dash.exp_tasks_xlsx")}</a>
                        <a class="btn btn--ghost" href="/export/tasks.csv" download="task-results.csv" rel="external"><Icon name="download" />{t(l, "dash.exp_tasks_csv")}</a>
                    </div>
                    {d.public_url.clone().map(|u| view! {
                        <p class="meta mt-3"><a class="t-accent" href=u rel="external">{t(l, "rank.public_link")}</a></p>
                    })}
                </section>
            </div>
        </div>
    }
}

#[component]
pub fn ProgramsView() -> impl IntoView {
    let l = use_lang();
    let create = ServerAction::<CreateProgram>::new();
    let status = ServerAction::<SetProgramStatus>::new();
    let switch = ServerAction::<SwitchProgram>::new();
    let weights = ServerAction::<SetWeights>::new();
    let update = ServerAction::<UpdateProgram>::new();
    let editing = RwSignal::new(None::<i64>);
    Effect::new(move |_| {
        if matches!(switch.value().get(), Some(Ok(())))
            || matches!(create.value().get(), Some(Ok(_)))
        {
            hard_go("/admin/programs");
        }
    });
    Effect::new(move |_| {
        if matches!(update.value().get(), Some(Ok(()))) {
            editing.set(None);
        }
    });
    let data = Resource::new(
        move || {
            (
                status.version().get(),
                weights.version().get(),
                update.version().get(),
            )
        },
        |_| get_programs(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "prog.title") sub=t(l, "prog.sub") />
            <Transition fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => {
                            let w = d.weights;
                            let slug = d.org_slug.clone();
                            view! {
                                <section class="card card--flush mb-6" aria-labelledby="h-progs">
                                    <div class="card__head"><h2 class="card__title" id="h-progs">{t(l, "prog.list")}</h2><span class="card__sub mono">{d.programs.len()}</span></div>
                                    <div class="list list--pad">
                                        {d.programs.iter().map(|p| {
                                            let pid = p.id;
                                            let archived = p.status == "archived";
                                            let kind = format!("kind.{}", p.kind);
                                            let pp = p.clone();
                                            let public_url = format!("/o/{}/p/{}/reytinq", slug, p.id);
                                            let dates = if p.starts_on.is_empty() && p.ends_on.is_empty() { String::new() } else { format!(", {}", tf(l, "prog.dates", &[&p.starts_on, &p.ends_on])) };
                                            view! {
                                                <div class="list__row list__row--wrap">
                                                    <Avatar name=p.name.clone() team=true />
                                                    <span class="list__main">
                                                        <span class="list__title">
                                                            {p.name.clone()}
                                                            {p.current.then(|| view! { <span class="badge badge--accent">{t(l, "prog.current")}</span> })}
                                                            {archived.then(|| view! { <span class="badge">{t(l, "prog.archived")}</span> })}
                                                        </span>
                                                        <span class="list__sub">{format!("{}{}", t(l, &kind), dates)}</span>
                                                        {p.public_leaderboard.then(|| view! { <a class="list__sub t-accent" href=public_url.clone() rel="external">{t(l, "prog.public_on")}</a> })}
                                                    </span>
                                                    <span class="list__end list__end--wrap">
                                                        {(!p.current).then(|| view! {
                                                            <button class="btn btn--secondary btn--sm" type="button" on:click=move |_| { switch.dispatch(SwitchProgram { program_id: pid }); }>{t(l, "prog.open")}</button>
                                                        })}
                                                        <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| editing.set(if editing.get_untracked() == Some(pid) { None } else { Some(pid) })>
                                                            <Icon name="pencil" class="icon--16" />{t(l, "common.edit")}
                                                        </button>
                                                        <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| { status.dispatch(SetProgramStatus { program_id: pid, archived: !archived }); }>
                                                            <Icon name="archive" class="icon--16" />{if archived { t(l, "prog.restore") } else { t(l, "prog.archive") }}
                                                        </button>
                                                    </span>
                                                    {move || (editing.get() == Some(pid)).then(|| program_form(l, update, pp.clone()))}
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                    <div class="card__pad">
                                        <ActionError value=status.value() />
                                        <ActionError value=switch.value() />
                                    </div>
                                </section>
                                <div class="cols cols--half">
                                    <section class="card" id="weights" aria-labelledby="h-w">
                                        <h2 class="card__title" id="h-w">{t(l, "prog.weights")}</h2>
                                        <p class="meta mt-1 mb-4">{t(l, "prog.weights_hint")}</p>
                                        <ActionForm action=weights attr:class="settings">
                                            <div class="settings__row">
                                                <label class="field"><span class="field__label">{t(l, "rank.c_xp")}</span><input class="input" name="module_xp" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.module_xp) /></label>
                                                <label class="field"><span class="field__label">{t(l, "rank.c_quality")}</span><input class="input" name="task_quality" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.task_quality) /></label>
                                            </div>
                                            <div class="settings__row">
                                                <label class="field"><span class="field__label">{t(l, "rank.c_on_time")}</span><input class="input" name="on_time" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.on_time) /></label>
                                                <label class="field"><span class="field__label">{t(l, "rank.c_demoday")}</span><input class="input" name="demoday" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.demoday) /></label>
                                            </div>
                                            <ActionError value=weights.value() />
                                            <ActionOk value=weights.value() key="common.saved" />
                                            <div><button class="btn btn--primary" type="submit">{t(l, "common.save")}</button></div>
                                        </ActionForm>
                                    </section>
                                    <section class="card" aria-labelledby="h-new">
                                        <h2 class="card__title mb-4" id="h-new">{t(l, "prog.new")}</h2>
                                        <ActionForm action=create attr:class="settings">
                                            <label class="field"><span class="field__label">{t(l, "common.name")}</span><input class="input" name="name" required /></label>
                                            <label class="field"><span class="field__label">{t(l, "prog.kind")}</span>
                                                <span class="select-wrap">
                                                    <select class="select" name="kind">{kind_options(l, "incubation")}</select>
                                                    <Icon name="chevron-down" class="icon--16" />
                                                </span>
                                            </label>
                                            <div class="settings__row">
                                                <label class="field"><span class="field__label">{t(l, "prog.starts")}</span><input class="input" name="starts_on" type="date" /></label>
                                                <label class="field"><span class="field__label">{t(l, "prog.ends")}</span><input class="input" name="ends_on" type="date" /></label>
                                            </div>
                                            <ActionError value=create.value() />
                                            <div><button class="btn btn--secondary" type="submit"><Icon name="plus" class="icon--16" />{t(l, "prog.create")}</button></div>
                                        </ActionForm>
                                    </section>
                                </div>
                            }
                                .into_any()
                        }
                    }
                })}
            </Transition>
        </AppFrame>
    }
}

pub fn kind_options(l: Lang, cur: &str) -> impl IntoView {
    let cur = cur.to_string();
    [
        "incubation",
        "acceleration",
        "hackathon",
        "practicum",
        "bootcamp",
    ]
    .into_iter()
    .map(|k| view! { <option value=k selected=cur == k>{t(l, &format!("kind.{k}"))}</option> })
    .collect_view()
}

fn program_form(l: Lang, update: ServerAction<UpdateProgram>, p: ProgramDto) -> impl IntoView {
    view! {
        <ActionForm action=update attr:class="settings inline-edit">
            <input type="hidden" name="program_id" value=p.id.to_string() />
            <div class="settings__row">
                <label class="field"><span class="field__label">{t(l, "common.name")}</span><input class="input" name="name" required value=p.name.clone() /></label>
                <label class="field"><span class="field__label">{t(l, "prog.kind")}</span>
                    <span class="select-wrap">
                        <select class="select" name="kind">{kind_options(l, &p.kind)}</select>
                        <Icon name="chevron-down" class="icon--16" />
                    </span>
                </label>
            </div>
            <div class="settings__row">
                <label class="field"><span class="field__label">{t(l, "prog.starts")}</span><input class="input" name="starts_on" type="date" value=p.starts_iso.clone() /></label>
                <label class="field"><span class="field__label">{t(l, "prog.ends")}</span><input class="input" name="ends_on" type="date" value=p.ends_iso.clone() /></label>
            </div>
            <label class="check">
                <input type="checkbox" name="public_leaderboard" value="on" checked=p.public_leaderboard />
                <span>{t(l, "prog.public_board")}</span>
            </label>
            <p class="field__hint">{t(l, "prog.public_hint")}</p>
            <ActionError value=update.value() />
            <div><button class="btn btn--primary btn--sm" type="submit">{t(l, "common.save")}</button></div>
        </ActionForm>
    }
}
