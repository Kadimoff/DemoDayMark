//! Coordinator and root pages.

use super::learn::ActivityList;
use super::{hard_go, pct, use_lang, ActionError, AppFrame, ErrorBox, Loading, PageHead};
use crate::api::*;
use crate::i18n::{t, Lang};
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;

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

fn dashboard_body(l: Lang, d: Dashboard) -> impl IntoView {
    let kpis = [
        ("dash.participants", d.participants),
        ("dash.teams", d.teams),
        ("dash.mentors", d.mentors),
        ("dash.modules", d.modules),
        ("dash.tasks", d.tasks),
        ("dash.waiting", d.waiting_reviews),
    ];
    view! {
        <PageHead title=t(l, "dash.title") sub=d.program_name.clone()>
            <a class="btn" href="/export/ranking.csv" download="ranking.csv">{t(l, "dash.export")}</a>
        </PageHead>
        <div class="kpis kpis6">
            {kpis.into_iter().map(|(k, v)| view! {
                <div class="kpi"><span class="kpi-label">{t(l, k)}</span><span class="kpi-value">{v}</span></div>
            }).collect_view()}
        </div>
        <section class="card">
            <h2>{t(l, "dash.heatmap")}</h2>
            <p class="muted small">{t(l, "dash.heatmap_hint")}</p>
            <div class="tablescroll">
                <table class="table heat">
                    <thead>
                        <tr>
                            <th scope="col">{t(l, "common.team")}</th>
                            {d.heat_modules.iter().enumerate().map(|(i, (_, title))| view! {
                                <th scope="col" class="hm-col" title=title.clone()><span>{format!("M{}", i + 1)}</span></th>
                            }).collect_view()}
                        </tr>
                    </thead>
                    <tbody>
                        {d.heat_rows.iter().map(|(tid, name, vals)| view! {
                            <tr>
                                <th scope="row"><a href=format!("/teams/{tid}")>{name.clone()}</a></th>
                                {vals.iter().map(|v| {
                                    let lvl = (v * 4.0).round() as i32;
                                    view! { <td class=format!("hm hm-{lvl}") title=pct(*v)>{pct(*v)}</td> }
                                }).collect_view()}
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
            <ol class="hm-legend small muted">
                {d.heat_modules.iter().enumerate().map(|(i, (id, title))| view! {
                    <li><a href=format!("/modules/{id}")>{format!("M{}: {title}", i + 1)}</a></li>
                }).collect_view()}
            </ol>
        </section>
        <div class="grid2">
            <section class="card">
                <h2>{format!("{} ({})", t(l, "dash.at_risk"), d.at_risk.len())}</h2>
                {if d.at_risk.is_empty() {
                    view! { <p class="muted">{t(l, "dash.no_risk")}</p> }.into_any()
                } else {
                    view! {
                        <ul class="list">
                            {d.at_risk.iter().map(|r| {
                                let href = if r.kind == "team" { format!("/teams/{}", r.id) } else { format!("/u/{}", r.id) };
                                let detail = if r.reason == "risk.overdue" {
                                    format!("{}: {}", t(l, "risk.overdue"), r.detail)
                                } else if r.detail.is_empty() {
                                    t(l, "risk.never").to_string()
                                } else {
                                    format!("{}: {}", t(l, "risk.inactive"), r.detail)
                                };
                                view! {
                                    <li class="row">
                                        <a class="row-main" href=href>{r.name.clone()}</a>
                                        <span class="row-side"><span class="badge st-overdue">{detail}</span></span>
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                    }.into_any()
                }}
            </section>
            <section class="card">
                <h2>{t(l, "dash.recent")}</h2>
                <ActivityList rows=d.recent.clone() />
            </section>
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
    Effect::new(move |_| {
        if matches!(switch.value().get(), Some(Ok(())))
            || matches!(create.value().get(), Some(Ok(_)))
        {
            hard_go("/admin/programs");
        }
    });
    let data = Resource::new(
        move || (status.version().get(), weights.version().get()),
        |_| get_programs(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "prog.title") />
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => {
                            let w = d.weights;
                            view! {
                                <section class="card">
                                    <h2>{t(l, "prog.list")}</h2>
                                    <ul class="list">
                                        {d.programs.iter().map(|p| {
                                            let pid = p.id;
                                            let archived = p.status == "archived";
                                            let kind = format!("kind.{}", p.kind);
                                            view! {
                                                <li class="row">
                                                    <span class="row-main">
                                                        <span class="row-title">{p.name.clone()}{p.current.then(|| view! { <span class="badge st-open">{t(l, "prog.current")}</span> })}</span>
                                                        <span class="row-meta muted">{format!("{}, {} {}", t(l, &kind), p.starts_on, p.ends_on)}</span>
                                                    </span>
                                                    <span class="row-side btnrow">
                                                        {archived.then(|| view! { <span class="badge">{t(l, "prog.archived")}</span> })}
                                                        {(!p.current).then(|| view! {
                                                            <button class="btn btn-small" type="button" on:click=move |_| { switch.dispatch(SwitchProgram { program_id: pid }); }>{t(l, "prog.open")}</button>
                                                        })}
                                                        <button class="btn btn-small" type="button" on:click=move |_| { status.dispatch(SetProgramStatus { program_id: pid, archived: !archived }); }>
                                                            {if archived { t(l, "prog.restore") } else { t(l, "prog.archive") }}
                                                        </button>
                                                    </span>
                                                </li>
                                            }
                                        }).collect_view()}
                                    </ul>
                                    <ActionError value=status.value() />
                                    <ActionError value=switch.value() />
                                </section>
                                <div class="grid2">
                                    <section class="card">
                                        <h2>{t(l, "prog.weights")}</h2>
                                        <p class="muted small">{t(l, "prog.weights_hint")}</p>
                                        <ActionForm action=weights attr:class="form">
                                            <div class="grid4">
                                                <label class="field"><span>{t(l, "rank.c_xp")}</span><input name="module_xp" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.module_xp) /></label>
                                                <label class="field"><span>{t(l, "rank.c_quality")}</span><input name="task_quality" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.task_quality) /></label>
                                                <label class="field"><span>{t(l, "rank.c_on_time")}</span><input name="on_time" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.on_time) /></label>
                                                <label class="field"><span>"DemoDay"</span><input name="demoday" type="number" step="0.05" min="0" max="100" value=format!("{:.2}", w.demoday) /></label>
                                            </div>
                                            <ActionError value=weights.value() />
                                            <button class="btn btn-primary" type="submit">{t(l, "common.save")}</button>
                                        </ActionForm>
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "prog.new")}</h2>
                                        <ActionForm action=create attr:class="form">
                                            <label class="field"><span>{t(l, "common.name")}</span><input name="name" required /></label>
                                            <label class="field"><span>{t(l, "prog.kind")}</span>
                                                <select name="kind">
                                                    {["incubation", "acceleration", "hackathon", "practicum", "bootcamp"].into_iter().map(|k| view! {
                                                        <option value=k>{t(l, &format!("kind.{k}"))}</option>
                                                    }).collect_view()}
                                                </select>
                                            </label>
                                            <div class="grid2 tight">
                                                <label class="field"><span>{t(l, "prog.starts")}</span><input name="starts_on" type="date" /></label>
                                                <label class="field"><span>{t(l, "prog.ends")}</span><input name="ends_on" type="date" /></label>
                                            </div>
                                            <ActionError value=create.value() />
                                            <button class="btn btn-primary" type="submit">{t(l, "prog.create")}</button>
                                        </ActionForm>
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
pub fn MapEditorView() -> impl IntoView {
    let l = use_lang();
    let track = ServerAction::<AddTrack>::new();
    let module = ServerAction::<SaveModule>::new();
    let pre = ServerAction::<AddPrereq>::new();
    let unpre = ServerAction::<RemovePrereq>::new();
    let item = ServerAction::<AddItem>::new();
    let unitem = ServerAction::<RemoveItem>::new();
    let weight = ServerAction::<SetSkillWeight>::new();
    let data = Resource::new(
        move || {
            (
                track.version().get(),
                module.version().get(),
                pre.version().get(),
                unpre.version().get(),
                item.version().get(),
                unitem.version().get(),
                weight.version().get(),
            )
        },
        |_| get_map_admin(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "editor.title") sub=t(l, "editor.sub")>
                <a class="btn" href="/map">{t(l, "editor.preview")}</a>
            </PageHead>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => {
                            let all_mods: Vec<(i64, String)> = d.modules.iter().map(|m| (m.id, m.title.clone())).collect();
                            let tracks = d.tracks.clone();
                            let skills = d.skills.clone();
                            view! {
                                <div class="grid2">
                                    <section class="card">
                                        <h2>{t(l, "editor.tracks")}</h2>
                                        <ul class="chips">{tracks.iter().map(|tr| view! { <li class=format!("chip tr-{}", tr.color)>{tr.name.clone()}</li> }).collect_view()}</ul>
                                        <ActionForm action=track attr:class="form inline-form">
                                            <label class="field"><span>{t(l, "editor.new_track")}</span><input name="name" required /></label>
                                            <button class="btn" type="submit">{t(l, "common.add")}</button>
                                        </ActionForm>
                                        <ActionError value=track.value() />
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "editor.new_module")}</h2>
                                        <ModuleForm action=module tracks=tracks.clone() m=None />
                                    </section>
                                </div>
                                <section class="card">
                                    <h2>{format!("{} ({})", t(l, "editor.modules"), d.modules.len())}</h2>
                                    <ActionError value=pre.value() />
                                    <ActionError value=item.value() />
                                    <ActionError value=weight.value() />
                                    <div class="modlist">
                                        {d.modules.iter().map(|m| {
                                            let mid = m.id;
                                            let others: Vec<(i64, String)> = all_mods.iter().filter(|x| x.0 != mid && !m.prereqs.iter().any(|p| p.0 == x.0)).cloned().collect();
                                            let ck = format!("check.{}", m.check_kind);
                                            view! {
                                                <details class="moditem">
                                                    <summary>
                                                        <span class="idtag">{format!("#{}", m.id)}</span>
                                                        <span class="row-title">{m.title.clone()}</span>
                                                        <span class="muted small">{format!(" {}, {} XP, {}, ({}, {})", m.track, m.xp, t(l, &ck), m.x, m.y)}</span>
                                                    </summary>
                                                    <div class="grid2">
                                                        <div>
                                                            <h3>{t(l, "editor.edit")}</h3>
                                                            <ModuleForm action=module tracks=tracks.clone() m=Some(m.clone()) />
                                                        </div>
                                                        <div>
                                                            <h3>{t(l, "editor.prereqs")}</h3>
                                                            <ul class="chips">
                                                                {m.prereqs.iter().map(|(pid, title)| {
                                                                    let pid = *pid;
                                                                    view! {
                                                                        <li class="chip">{title.clone()}
                                                                            <button type="button" class="chip-x" aria-label=t(l, "common.remove")
                                                                                on:click=move |_| { unpre.dispatch(RemovePrereq { module_id: mid, prereq_id: pid }); }>"x"</button>
                                                                        </li>
                                                                    }
                                                                }).collect_view()}
                                                            </ul>
                                                            <ActionForm action=pre attr:class="form inline-form">
                                                                <input type="hidden" name="module_id" value=mid.to_string() />
                                                                <label class="field"><span>{t(l, "editor.add_prereq")}</span>
                                                                    <select name="prereq_id">
                                                                        {others.into_iter().map(|(id, title)| view! { <option value=id.to_string()>{title}</option> }).collect_view()}
                                                                    </select>
                                                                </label>
                                                                <button class="btn" type="submit">{t(l, "common.add")}</button>
                                                            </ActionForm>
                                                            <h3>{t(l, "editor.skill_weights")}</h3>
                                                            <ul class="scores">
                                                                {skills.iter().map(|s| {
                                                                    let sid = s.id;
                                                                    let cur = m.skill_weights.iter().find(|w| w.0 == sid).map(|w| w.2).unwrap_or(0.0);
                                                                    view! {
                                                                        <li>
                                                                            <span>{s.name.clone()}</span>
                                                                            <select aria-label=s.name.clone() on:change=move |ev| {
                                                                                weight.dispatch(SetSkillWeight { module_id: mid, skill_id: sid, weight: event_target_value(&ev) });
                                                                            }>
                                                                                {[0.0, 0.25, 0.5, 0.75, 1.0].into_iter().map(|v| view! {
                                                                                    <option value=format!("{v}") selected=(cur - v).abs() < 0.01>{pct(v)}</option>
                                                                                }).collect_view()}
                                                                            </select>
                                                                        </li>
                                                                    }
                                                                }).collect_view()}
                                                            </ul>
                                                        </div>
                                                    </div>
                                                    <h3>{t(l, "editor.items")}</h3>
                                                    <ul class="list">
                                                        {m.items.iter().map(|it| {
                                                            let iid = it.id;
                                                            let k = format!("item.{}", it.kind);
                                                            view! {
                                                                <li class="row">
                                                                    <span class="row-main">{it.title.clone()}" "<span class="badge badge-soft">{t(l, &k)}</span></span>
                                                                    <button class="btn btn-small" type="button" on:click=move |_| { unitem.dispatch(RemoveItem { item_id: iid }); }>{t(l, "common.remove")}</button>
                                                                </li>
                                                            }
                                                        }).collect_view()}
                                                    </ul>
                                                    <ActionForm action=item attr:class="form">
                                                        <input type="hidden" name="module_id" value=mid.to_string() />
                                                        <div class="grid2 tight">
                                                            <label class="field"><span>{t(l, "editor.item_kind")}</span>
                                                                <select name="kind">
                                                                    {["topic", "material", "quiz", "practical"].into_iter().map(|k| view! { <option value=k>{t(l, &format!("item.{k}"))}</option> }).collect_view()}
                                                                </select>
                                                            </label>
                                                            <label class="field"><span>{t(l, "editor.item_title")}</span><input name="title" required /></label>
                                                        </div>
                                                        <label class="field"><span>{t(l, "editor.item_body")}</span><textarea name="body" rows="2"></textarea></label>
                                                        <label class="field"><span>{t(l, "editor.item_url")}</span><input name="url" type="url" placeholder="https://" /></label>
                                                        <div class="grid2 tight">
                                                            <label class="field"><span>{t(l, "editor.quiz_options")}</span><textarea name="options" rows="3"></textarea></label>
                                                            <label class="field"><span>{t(l, "editor.quiz_answer")}</span><input name="answer" type="number" min="1" max="10" /></label>
                                                        </div>
                                                        <button class="btn" type="submit">{t(l, "editor.add_item")}</button>
                                                    </ActionForm>
                                                </details>
                                            }
                                        }).collect_view()}
                                    </div>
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

#[component]
fn ModuleForm(
    action: ServerAction<SaveModule>,
    tracks: Vec<TrackDto>,
    m: Option<AdminModule>,
) -> impl IntoView {
    let l = use_lang();
    let id = m.as_ref().map(|m| m.id.to_string()).unwrap_or_default();
    let cur_track = m.as_ref().map(|m| m.track_id).unwrap_or(0);
    let check = m
        .as_ref()
        .map(|m| m.check_kind.clone())
        .unwrap_or_else(|| "none".into());
    view! {
        <ActionForm action=action attr:class="form">
            <input type="hidden" name="module_id" value=id />
            <div class="grid2 tight">
                <label class="field"><span>{t(l, "editor.track")}</span>
                    <select name="track_id">
                        {tracks.into_iter().map(|tr| view! { <option value=tr.id.to_string() selected=tr.id == cur_track>{tr.name}</option> }).collect_view()}
                    </select>
                </label>
                <label class="field"><span>{t(l, "editor.title_f")}</span><input name="title" required value=m.as_ref().map(|m| m.title.clone()).unwrap_or_default() /></label>
            </div>
            <label class="field"><span>{t(l, "editor.summary")}</span><textarea name="summary" rows="2">{m.as_ref().map(|m| m.summary.clone()).unwrap_or_default()}</textarea></label>
            <div class="grid4">
                <label class="field"><span>"XP"</span><input name="xp" type="number" min="0" max="10000" value=m.as_ref().map(|m| m.xp).unwrap_or(100).to_string() /></label>
                <label class="field"><span>{t(l, "editor.col")}</span><input name="x" type="number" min="0" max="40" value=m.as_ref().map(|m| m.x).unwrap_or(0).to_string() /></label>
                <label class="field"><span>{t(l, "editor.row")}</span><input name="y" type="number" min="0" max="40" value=m.as_ref().map(|m| m.y).unwrap_or(0).to_string() /></label>
                <label class="field"><span>{t(l, "editor.check")}</span>
                    <select name="check_kind">
                        {["none", "quiz", "practical"].into_iter().map(|k| view! { <option value=k selected=check == k>{t(l, &format!("check.{k}"))}</option> }).collect_view()}
                    </select>
                </label>
            </div>
            <ActionError value=action.value() />
            <button class="btn btn-primary" type="submit">{t(l, "common.save")}</button>
        </ActionForm>
    }
}

#[component]
pub fn TasksAdminView() -> impl IntoView {
    let l = use_lang();
    let task = ServerAction::<CreateTask>::new();
    let rubric = ServerAction::<CreateRubric>::new();
    let data = Resource::new(
        move || (task.version().get(), rubric.version().get()),
        |_| get_tasks_admin(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "tadmin.title") />
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => { let rub_opts = d.rubrics.clone(); let team_opts = d.teams.clone(); let part_opts = d.participants.clone(); view! {
                            <section class="card">
                                <h2>{format!("{} ({})", t(l, "tadmin.list"), d.tasks.len())}</h2>
                                <div class="tablescroll">
                                    <table class="table">
                                        <thead><tr>
                                            <th scope="col">{t(l, "editor.title_f")}</th>
                                            <th scope="col">{t(l, "task.assignee")}</th>
                                            <th scope="col">{t(l, "tasks.due")}</th>
                                            <th scope="col" class="num">{t(l, "task.weight")}</th>
                                            <th scope="col">{t(l, "task.rubric")}</th>
                                            <th scope="col" class="num">{t(l, "tadmin.subs")}</th>
                                        </tr></thead>
                                        <tbody>
                                            {d.tasks.iter().map(|tk| view! {
                                                <tr>
                                                    <th scope="row"><span class="idtag">{format!("#{}", tk.id)}</span><a href=format!("/tasks/{}", tk.id)>{tk.title.clone()}</a></th>
                                                    <td>{if tk.assignee == "*" { t(l, "assign.all").to_string() } else { tk.assignee.clone() }}</td>
                                                    <td>{tk.due.clone()}</td>
                                                    <td class="num">{format!("{}", tk.weight)}</td>
                                                    <td>{tk.rubric.clone().unwrap_or_default()}</td>
                                                    <td class="num">{format!("{} / {}", tk.reviewed, tk.submissions)}</td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>
                            <div class="grid2">
                                <section class="card">
                                    <h2>{t(l, "tadmin.new")}</h2>
                                    <ActionForm action=task attr:class="form">
                                        <label class="field"><span>{t(l, "editor.title_f")}</span><input name="title" required /></label>
                                        <label class="field"><span>{t(l, "tadmin.desc")}</span><textarea name="description" rows="3"></textarea></label>
                                        <label class="field"><span>{t(l, "task.assignee")}</span>
                                            <select name="assignee">
                                                <option value="all">{t(l, "assign.all")}</option>
                                                <optgroup label=t(l, "assign.team")>
                                                    {team_opts.iter().map(|(id, n)| view! { <option value=format!("team:{id}")>{n.clone()}</option> }).collect_view()}
                                                </optgroup>
                                                <optgroup label=t(l, "assign.user")>
                                                    {part_opts.iter().map(|(id, n)| view! { <option value=format!("user:{id}")>{n.clone()}</option> }).collect_view()}
                                                </optgroup>
                                            </select>
                                        </label>
                                        <div class="grid2 tight">
                                            <label class="field"><span>{t(l, "tasks.due")}</span><input name="due" type="datetime-local" /></label>
                                            <label class="field"><span>{t(l, "task.weight")}</span><input name="weight" type="number" step="0.5" min="0" max="100" value="1" /></label>
                                        </div>
                                        <div class="grid2 tight">
                                            <label class="field"><span>{t(l, "task.rubric")}</span>
                                                <select name="rubric_id">
                                                    <option value="">{t(l, "tadmin.no_rubric")}</option>
                                                    {rub_opts.iter().map(|r| view! { <option value=r.id.to_string()>{r.name.clone()}</option> }).collect_view()}
                                                </select>
                                            </label>
                                            <label class="field"><span>{t(l, "task.kind")}</span>
                                                <select name="submission_kind">
                                                    {["any", "link", "text", "file"].into_iter().map(|k| view! { <option value=k>{t(l, &format!("sk.{k}"))}</option> }).collect_view()}
                                                </select>
                                            </label>
                                        </div>
                                        <ActionError value=task.value() />
                                        <button class="btn btn-primary" type="submit">{t(l, "tadmin.create")}</button>
                                    </ActionForm>
                                </section>
                                <section class="card">
                                    <h2>{t(l, "tadmin.rubrics")}</h2>
                                    <ul class="list">
                                        {d.rubrics.iter().map(|r| view! {
                                            <li>
                                                <strong>{r.name.clone()}</strong>
                                                <span class="muted small block">{r.criteria.iter().map(|c| format!("{} (0..{}, x{})", c.title, c.max_score, c.weight)).collect::<Vec<_>>().join(", ")}</span>
                                            </li>
                                        }).collect_view()}
                                    </ul>
                                    <h3>{t(l, "tadmin.new_rubric")}</h3>
                                    <ActionForm action=rubric attr:class="form">
                                        <label class="field"><span>{t(l, "common.name")}</span><input name="name" required /></label>
                                        <label class="field"><span>{t(l, "tadmin.criteria")}</span>
                                            <textarea name="criteria" rows="4" required placeholder="Problem | 5 | 1"></textarea>
                                            <small class="muted">{t(l, "tadmin.criteria_hint")}</small>
                                        </label>
                                        <ActionError value=rubric.value() />
                                        <button class="btn" type="submit">{t(l, "common.add")}</button>
                                    </ActionForm>
                                </section>
                            </div>
                        }
                            .into_any() }
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

#[component]
pub fn PeopleView() -> impl IntoView {
    let l = use_lang();
    let team = ServerAction::<CreateTeam>::new();
    let member = ServerAction::<SetMemberTeam>::new();
    let mentor = ServerAction::<AssignMentor>::new();
    let invite = ServerAction::<CreateInvite>::new();
    let milestone = ServerAction::<CreateMilestone>::new();
    let data = Resource::new(
        move || {
            (
                team.version().get(),
                member.version().get(),
                mentor.version().get(),
                invite.version().get(),
                milestone.version().get(),
            )
        },
        |_| get_people(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "people.title") />
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => {
                            let teams_opts: Vec<(i64, String)> = d.teams.iter().map(|t| (t.id, t.name.clone())).collect();
                            let teams_opts2 = teams_opts.clone();
                            let teams_opts3 = teams_opts.clone();
                            view! {
                                <div class="grid2">
                                    <section class="card">
                                        <h2>{t(l, "people.invites")}</h2>
                                        <ActionForm action=invite attr:class="form">
                                            <div class="grid2 tight">
                                                <label class="field"><span>{t(l, "join.role")}</span>
                                                    <select name="role">
                                                        <option value="participant">{t(l, "role.participant")}</option>
                                                        <option value="mentor">{t(l, "role.mentor")}</option>
                                                    </select>
                                                </label>
                                                <label class="field"><span>{t(l, "common.team")}</span>
                                                    <select name="team_id">
                                                        <option value="">{t(l, "people.no_team")}</option>
                                                        {teams_opts.iter().map(|(id, n)| view! { <option value=id.to_string()>{n.clone()}</option> }).collect_view()}
                                                    </select>
                                                </label>
                                            </div>
                                            <label class="field"><span>{t(l, "people.max_uses")}</span><input name="max_uses" type="number" min="1" max="1000" value="30" /></label>
                                            <ActionError value=invite.value() />
                                            <button class="btn btn-primary" type="submit">{t(l, "people.create_invite")}</button>
                                        </ActionForm>
                                        {move || invite.value().get().and_then(|r| r.ok()).map(|code| view! {
                                            <p class="notice notice-ok" role="status">{t(l, "people.invite_ready")}" "<code>{format!("/join/{code}")}</code></p>
                                        })}
                                        <ul class="list">
                                            {d.invites.iter().map(|i| {
                                                let rk = format!("role.{}", i.role);
                                                view! {
                                                    <li class="row">
                                                        <span class="row-main"><code>{format!("/join/{}", i.code)}</code></span>
                                                        <span class="row-side small muted">{format!("{}{}, {}/{}", t(l, &rk), i.team.clone().map(|tm| format!(", {tm}")).unwrap_or_default(), i.uses, i.max_uses)}</span>
                                                    </li>
                                                }
                                            }).collect_view()}
                                        </ul>
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "people.teams")}</h2>
                                        <ul class="list">
                                            {d.teams.iter().map(|tm| view! {
                                                <li class="row">
                                                    <a class="row-main" href=format!("/teams/{}", tm.id)>{tm.name.clone()}</a>
                                                    <span class="row-side small muted">{format!("{} {}, {}: {}", tm.members, t(l, "people.members_short"), t(l, "team.mentors"), if tm.mentors.is_empty() { "0".into() } else { tm.mentors.join(", ") })}</span>
                                                </li>
                                            }).collect_view()}
                                        </ul>
                                        <ActionForm action=team attr:class="form inline-form">
                                            <label class="field"><span>{t(l, "people.new_team")}</span><input name="name" required /></label>
                                            <button class="btn" type="submit">{t(l, "common.add")}</button>
                                        </ActionForm>
                                        <ActionError value=team.value() />
                                        <h3>{t(l, "people.assign_mentor")}</h3>
                                        <ActionForm action=mentor attr:class="form">
                                            <input type="hidden" name="assign" value="true" />
                                            <div class="grid2 tight">
                                                <label class="field"><span>{t(l, "role.mentor")}</span>
                                                    <select name="mentor_id">{d.mentors.iter().map(|(id, n)| view! { <option value=id.to_string()>{n.clone()}</option> }).collect_view()}</select>
                                                </label>
                                                <label class="field"><span>{t(l, "common.team")}</span>
                                                    <select name="team_id">{teams_opts2.iter().map(|(id, n)| view! { <option value=id.to_string()>{n.clone()}</option> }).collect_view()}</select>
                                                </label>
                                            </div>
                                            <ActionError value=mentor.value() />
                                            <button class="btn" type="submit">{t(l, "people.assign")}</button>
                                        </ActionForm>
                                    </section>
                                </div>
                                <section class="card">
                                    <h2>{format!("{} ({})", t(l, "people.members"), d.members.len())}</h2>
                                    <div class="tablescroll">
                                        <table class="table">
                                            <thead><tr>
                                                <th scope="col">{t(l, "common.name")}</th>
                                                <th scope="col">{t(l, "login.username")}</th>
                                                <th scope="col">{t(l, "join.role")}</th>
                                                <th scope="col">{t(l, "common.team")}</th>
                                            </tr></thead>
                                            <tbody>
                                                {d.members.iter().map(|p| {
                                                    let rk = format!("role.{}", p.role);
                                                    let uid = p.id;
                                                    let cur = p.team.clone();
                                                    let is_part = p.role == "participant";
                                                    view! {
                                                        <tr>
                                                            <th scope="row"><a href=format!("/u/{}", p.id)>{p.name.clone()}</a></th>
                                                            <td>{p.username.clone()}</td>
                                                            <td>{t(l, &rk)}</td>
                                                            <td>
                                                                {if is_part {
                                                                    view! {
                                                                        <select aria-label=t(l, "common.team") on:change=move |ev| {
                                                                            let v = event_target_value(&ev);
                                                                            member.dispatch(SetMemberTeam { user_id: uid, team_id: if v.is_empty() { None } else { Some(v) } });
                                                                        }>
                                                                            <option value="">{t(l, "people.no_team")}</option>
                                                                            {teams_opts3.iter().map(|(id, n)| view! { <option value=id.to_string() selected=cur.as_deref() == Some(n.as_str())>{n.clone()}</option> }).collect_view()}
                                                                        </select>
                                                                    }.into_any()
                                                                } else {
                                                                    view! { <span class="muted">{cur.unwrap_or_default()}</span> }.into_any()
                                                                }}
                                                            </td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                    <ActionError value=member.value() />
                                </section>
                                <section class="card">
                                    <h2>{t(l, "people.milestone")}</h2>
                                    <p class="muted small">{t(l, "people.milestone_hint")}</p>
                                    <ActionForm action=milestone attr:class="form">
                                        <label class="field"><span>{t(l, "editor.title_f")}</span><input name="title" required /></label>
                                        <div class="grid2 tight">
                                            <label class="field"><span>{t(l, "people.ms_modules")}</span><input name="modules" placeholder="12, 14" /></label>
                                            <label class="field"><span>{t(l, "people.ms_tasks")}</span><input name="tasks" placeholder="3" /></label>
                                        </div>
                                        <ActionError value=milestone.value() />
                                        <button class="btn" type="submit">{t(l, "common.add")}</button>
                                    </ActionForm>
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

#[component]
pub fn RootView() -> impl IntoView {
    let l = use_lang();
    let create = ServerAction::<RootCreateOrg>::new();
    let toggle = ServerAction::<RootSetOrgActive>::new();
    let data = Resource::new(
        move || (create.version().get(), toggle.version().get()),
        |_| get_root(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "root.title") sub=t(l, "root.sub") />
            <div class="grid2 grid-wide-left">
                <section class="card">
                    <h2>{t(l, "root.orgs")}</h2>
                    <Suspense fallback=|| view! { <Loading /> }>
                        {move || Suspend::new(async move {
                            match data.await {
                                Err(e) => view! { <ErrorBox e /> }.into_any(),
                                Ok(orgs) => view! {
                                    <ul class="list">
                                        {orgs.into_iter().map(|o| {
                                            let oid = o.id;
                                            let active = o.active;
                                            view! {
                                                <li class="row">
                                                    <span class="row-main">
                                                        <span class="row-title">{o.name.clone()}{(!active).then(|| view! { <span class="badge">{t(l, "root.inactive")}</span> })}</span>
                                                        <span class="row-meta muted">{format!("{}, {} {}, {} {}", o.slug, o.programs, t(l, "root.programs"), o.users, t(l, "root.users"))}</span>
                                                        <span class="row-meta muted">{o.coordinators.join(", ")}</span>
                                                    </span>
                                                    <button class="btn btn-small" type="button" on:click=move |_| { toggle.dispatch(RootSetOrgActive { org_id: oid, active: !active }); }>
                                                        {if active { t(l, "root.deactivate") } else { t(l, "root.activate") }}
                                                    </button>
                                                </li>
                                            }
                                        }).collect_view()}
                                    </ul>
                                }.into_any(),
                            }
                        })}
                    </Suspense>
                    <ActionError value=toggle.value() />
                </section>
                <section class="card">
                    <h2>{t(l, "root.new_org")}</h2>
                    <ActionForm action=create attr:class="form">
                        <label class="field"><span>{t(l, "common.name")}</span><input name="name" required /></label>
                        <label class="field"><span>{t(l, "root.slug")}</span><input name="slug" required pattern="[a-z0-9\\-]{2,40}" /></label>
                        <label class="field"><span>{t(l, "root.coord_name")}</span><input name="coord_name" required /></label>
                        <label class="field"><span>{t(l, "login.username")}</span><input name="coord_username" required autocapitalize="none" /></label>
                        <label class="field"><span>{t(l, "login.password")}</span><input name="coord_password" type="password" minlength="8" required autocomplete="new-password" /></label>
                        <ActionError value=create.value() />
                        {move || matches!(create.value().get(), Some(Ok(_))).then(|| view! { <p class="notice notice-ok" role="status">{t(l, "root.created")}</p> })}
                        <button class="btn btn-primary" type="submit">{t(l, "root.create")}</button>
                    </ActionForm>
                </section>
            </div>
        </AppFrame>
    }
}
