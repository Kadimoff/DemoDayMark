//! Coordinator: tasks (create, edit, delete) and rubrics (structured editor).

use super::{
    use_lang, ActionError, AppFrame, ConfirmDelete, Empty, ErrorBox, Icon, Loading, PageHead,
};
use crate::api::*;
use crate::i18n::{t, tf, Lang};
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;
use leptos_router::hooks::use_query_map;

#[derive(Clone, Copy)]
struct TActs {
    create: ServerAction<CreateTask>,
    update: ServerAction<UpdateTask>,
    delete: ServerAction<DeleteTask>,
    rubric: ServerAction<SaveRubric>,
    del_rubric: ServerAction<DeleteRubric>,
}

#[component]
pub fn TasksAdminView() -> impl IntoView {
    let l = use_lang();
    let q = use_query_map();
    let a = TActs {
        create: ServerAction::new(),
        update: ServerAction::new(),
        delete: ServerAction::new(),
        rubric: ServerAction::new(),
        del_rubric: ServerAction::new(),
    };
    let show_new = RwSignal::new(q.read_untracked().get("new").is_some());
    let editing = RwSignal::new(None::<i64>);
    let editing_rubric = RwSignal::new(None::<i64>);
    Effect::new(move |_| {
        if matches!(a.create.value().get(), Some(Ok(_))) {
            show_new.set(false);
        }
    });
    Effect::new(move |_| {
        if matches!(a.update.value().get(), Some(Ok(()))) {
            editing.set(None);
        }
    });
    Effect::new(move |_| {
        if matches!(a.rubric.value().get(), Some(Ok(_))) {
            editing_rubric.set(None);
        }
    });
    let data = Resource::new(
        move || {
            (
                a.create.version().get(),
                a.update.version().get(),
                a.delete.version().get(),
                a.rubric.version().get(),
                a.del_rubric.version().get(),
            )
        },
        |_| get_tasks_admin(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "tadmin.title") sub=t(l, "tadmin.sub")>
                <a class="btn btn--secondary" href="/export/tasks.xlsx" download="task-results.xlsx" rel="external"><Icon name="file-spreadsheet" class="icon--16" />"XLSX"</a>
                <a class="btn btn--secondary" href="/export/tasks.csv" download="task-results.csv" rel="external"><Icon name="download" class="icon--16" />"CSV"</a>
                <button class="btn btn--primary" type="button" aria-expanded=move || show_new.get().to_string() on:click=move |_| show_new.update(|v| *v = !*v)>
                    <Icon name="plus" class="icon--16" />{t(l, "tadmin.create")}
                </button>
            </PageHead>
            <Transition fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => body(l, d, a, show_new, editing, editing_rubric).into_any(),
                    }
                })}
            </Transition>
        </AppFrame>
    }
}

fn body(
    l: Lang,
    d: TasksAdmin,
    a: TActs,
    show_new: RwSignal<bool>,
    editing: RwSignal<Option<i64>>,
    editing_rubric: RwSignal<Option<i64>>,
) -> impl IntoView {
    let d2 = d.clone();
    let d3 = d.clone();
    view! {
        {move || show_new.get().then(|| view! {
            <section class="card mb-6" aria-labelledby="h-newtask">
                <div class="card__head"><h2 class="card__title" id="h-newtask">{t(l, "tadmin.new")}</h2></div>
                <TaskForm d=d2.clone() task=None create=Some(a.create) update=None />
            </section>
        })}
        <section class="card card--flush mb-6" aria-labelledby="h-tasks">
            <div class="card__head"><h2 class="card__title" id="h-tasks">{t(l, "tadmin.list")}</h2><span class="card__sub mono">{d.tasks.len()}</span></div>
            {if d.tasks.is_empty() {
                view! { <Empty icon="list-checks" title=t(l, "tadmin.empty") /> }.into_any()
            } else {
                view! {
                    <div class="list list--pad">
                        {d.tasks.iter().map(|tk| {
                            let tid = tk.id;
                            let tk2 = tk.clone();
                            let d4 = d3.clone();
                            let sub = format!(
                                "{}, {}{}",
                                tk.assignee,
                                if tk.due.is_empty() { t(l, "task.no_due").to_string() } else { tk.due.clone() },
                                tk.rubric.as_ref().map(|r| format!(", {r}")).unwrap_or_default()
                            );
                            view! {
                                <div class="list__row list__row--wrap">
                                    <span class="list__main">
                                        <a class="list__title" href=format!("/tasks/{tid}")>{tk.title.clone()}</a>
                                        <span class="list__sub">{sub}</span>
                                    </span>
                                    <span class="list__end list__end--wrap">
                                        <span class="meta mono">{tf(l, "tadmin.counts", &[&tk.submissions.to_string(), &tk.reviewed.to_string()])}</span>
                                        <button class="btn btn--ghost btn--sm" type="button" aria-expanded=move || (editing.get() == Some(tid)).to_string()
                                            on:click=move |_| editing.set(if editing.get_untracked() == Some(tid) { None } else { Some(tid) })>
                                            <Icon name="pencil" class="icon--16" />{t(l, "common.edit")}
                                        </button>
                                        {if tk.submissions == 0 {
                                            view! { <ConfirmDelete on_confirm=move |_| { a.delete.dispatch(DeleteTask { task_id: tid }); } what=tk.title.clone() /> }.into_any()
                                        } else {
                                            view! { <span class="meta" title=t(l, "tadmin.has_subs")><Icon name="archive" class="icon--16" /></span> }.into_any()
                                        }}
                                    </span>
                                    {move || (editing.get() == Some(tid)).then(|| view! {
                                        <div class="inline-edit">
                                            <TaskForm d=d4.clone() task=Some(tk2.clone()) create=None update=Some(a.update) />
                                        </div>
                                    })}
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
            <div class="card__pad"><ActionError value=a.delete.value() /></div>
        </section>
        <section class="card" aria-labelledby="h-rubrics">
            <div class="card__head">
                <div><h2 class="card__title" id="h-rubrics">{t(l, "tadmin.rubrics")}</h2><p class="card__sub">{t(l, "tadmin.rubrics_hint")}</p></div>
                <button class="btn btn--secondary btn--sm" type="button" on:click=move |_| editing_rubric.set(Some(0))><Icon name="plus" class="icon--16" />{t(l, "tadmin.new_rubric")}</button>
            </div>
            {move || (editing_rubric.get() == Some(0)).then(|| view! { <RubricEditor rubric=None action=a.rubric cancel=editing_rubric /> })}
            <div class="list">
                {d.rubrics.iter().map(|r| {
                    let rid = r.id;
                    let r2 = r.clone();
                    let max: i32 = r.criteria.iter().map(|c| c.max_score).sum();
                    view! {
                        <div class="list__row list__row--wrap">
                            <span class="list__main">
                                <span class="list__title list__title--sm">{r.name.clone()}</span>
                                <span class="list__sub">{tf(l, "tadmin.rubric_sub", &[&r.criteria.len().to_string(), &max.to_string(), &r.tasks.to_string()])}</span>
                            </span>
                            <span class="list__end list__end--wrap">
                                <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| editing_rubric.set(if editing_rubric.get_untracked() == Some(rid) { None } else { Some(rid) })>
                                    <Icon name="pencil" class="icon--16" />{t(l, "common.edit")}
                                </button>
                                {(r.tasks == 0).then(|| view! { <ConfirmDelete on_confirm=move |_| { a.del_rubric.dispatch(DeleteRubric { rubric_id: rid }); } what=r.name.clone() /> })}
                            </span>
                            {move || (editing_rubric.get() == Some(rid)).then(|| view! { <div class="inline-edit"><RubricEditor rubric=Some(r2.clone()) action=a.rubric cancel=editing_rubric /></div> })}
                        </div>
                    }
                }).collect_view()}
            </div>
            <ActionError value=a.del_rubric.value() />
        </section>
    }
}

#[component]
fn TaskForm(
    d: TasksAdmin,
    task: Option<AdminTask>,
    create: Option<ServerAction<CreateTask>>,
    update: Option<ServerAction<UpdateTask>>,
) -> impl IntoView {
    let l = use_lang();
    let cur_assignee = task
        .as_ref()
        .map(|t| t.assignee_key.clone())
        .unwrap_or_else(|| "all".into());
    let cur_rubric = task.as_ref().and_then(|t| t.rubric_id);
    let cur_kind = task
        .as_ref()
        .map(|t| t.submission_kind.clone())
        .unwrap_or_else(|| "any".into());
    let fields = view! {
        <label class="field"><span class="field__label">{t(l, "tadmin.title_f")}</span><input class="input" name="title" required maxlength="300" value=task.as_ref().map(|t| t.title.clone()).unwrap_or_default() /></label>
        <label class="field"><span class="field__label">{t(l, "tadmin.desc")}</span><textarea class="textarea" name="description" rows="4">{task.as_ref().map(|t| t.description.clone()).unwrap_or_default()}</textarea></label>
        <div class="settings__row">
            <label class="field"><span class="field__label">{t(l, "tadmin.assignee")}</span>
                <span class="select-wrap">
                    <select class="select" name="assignee">
                        <option value="all" selected=cur_assignee == "all">{t(l, "tadmin.all")}</option>
                        <optgroup label=t(l, "nav.teams")>
                            {d.teams.iter().map(|(id, n)| { let k = format!("team:{id}"); view! { <option value=k.clone() selected=cur_assignee == k>{n.clone()}</option> } }).collect_view()}
                        </optgroup>
                        <optgroup label=t(l, "tadmin.people")>
                            {d.participants.iter().map(|(id, n)| { let k = format!("user:{id}"); view! { <option value=k.clone() selected=cur_assignee == k>{n.clone()}</option> } }).collect_view()}
                        </optgroup>
                    </select>
                    <Icon name="chevron-down" class="icon--16" />
                </span>
            </label>
            <label class="field"><span class="field__label">{t(l, "tadmin.due")}</span><input class="input" name="due" type="datetime-local" value=task.as_ref().map(|t| t.due_local.clone()).unwrap_or_default() /></label>
        </div>
        <div class="settings__row settings__row--3">
            <label class="field"><span class="field__label">{t(l, "tadmin.weight")}</span><input class="input" name="weight" type="number" step="0.5" min="0" max="100" value=task.as_ref().map(|t| format!("{}", t.weight)).unwrap_or_else(|| "1".into()) /></label>
            <label class="field"><span class="field__label">{t(l, "tadmin.rubric")}</span>
                <span class="select-wrap">
                    <select class="select" name="rubric_id">
                        <option value="" selected=cur_rubric.is_none()>{t(l, "tadmin.no_rubric")}</option>
                        {d.rubrics.iter().map(|r| view! { <option value=r.id.to_string() selected=cur_rubric == Some(r.id)>{r.name.clone()}</option> }).collect_view()}
                    </select>
                    <Icon name="chevron-down" class="icon--16" />
                </span>
            </label>
            <label class="field"><span class="field__label">{t(l, "tadmin.kind")}</span>
                <span class="select-wrap">
                    <select class="select" name="submission_kind">
                        {["any", "link", "text", "file"].into_iter().map(|k| view! { <option value=k selected=cur_kind == k>{t(l, &format!("sk.{k}"))}</option> }).collect_view()}
                    </select>
                    <Icon name="chevron-down" class="icon--16" />
                </span>
            </label>
        </div>
    };
    match (create, update, task) {
        (_, Some(up), Some(tk)) => view! {
            <ActionForm action=up attr:class="settings">
                <input type="hidden" name="task_id" value=tk.id.to_string() />
                {fields}
                <ActionError value=up.value() />
                <div><button class="btn btn--primary btn--sm" type="submit">{t(l, "common.save")}</button></div>
            </ActionForm>
        }
        .into_any(),
        (Some(cr), _, _) => view! {
            <ActionForm action=cr attr:class="settings">
                {fields}
                <p class="field__hint">{t(l, "tadmin.notify_hint")}</p>
                <ActionError value=cr.value() />
                <div><button class="btn btn--primary" type="submit"><Icon name="plus" class="icon--16" />{t(l, "tadmin.create")}</button></div>
            </ActionForm>
        }
        .into_any(),
        _ => ().into_any(),
    }
}

/// Rubric editor: rows of criterion, max score and weight; add, remove, reorder.
#[component]
fn RubricEditor(
    rubric: Option<RubricDto>,
    action: ServerAction<SaveRubric>,
    cancel: RwSignal<Option<i64>>,
) -> impl IntoView {
    let l = use_lang();
    let rid = rubric.as_ref().map(|r| r.id);
    let frozen = rubric.as_ref().map(|r| r.frozen).unwrap_or(false);
    let name = RwSignal::new(rubric.as_ref().map(|r| r.name.clone()).unwrap_or_default());
    let start: Vec<(u32, CriterionInput)> = rubric
        .as_ref()
        .map(|r| {
            r.criteria
                .iter()
                .map(|c| CriterionInput {
                    title: c.title.clone(),
                    max_score: c.max_score,
                    weight: c.weight,
                })
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            vec![CriterionInput {
                title: String::new(),
                max_score: 5,
                weight: 1.0,
            }]
        })
        .into_iter()
        .enumerate()
        .map(|(i, c)| (i as u32, c))
        .collect();
    let rows = RwSignal::new(start);
    let next = RwSignal::new(1000u32);
    let save = move |_| {
        action.dispatch(SaveRubric {
            rubric_id: rid,
            name: name.get_untracked(),
            criteria: rows.get_untracked().into_iter().map(|r| r.1).collect(),
        });
    };
    view! {
        <div class="rubric-editor">
            <label class="field">
                <span class="field__label">{t(l, "tadmin.rubric_name")}</span>
                <input class="input" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
            </label>
            {frozen.then(|| view! { <p class="field__hint">{t(l, "tadmin.frozen")}</p> })}
            <div class="crit-head" aria-hidden="true">
                <span>{t(l, "tadmin.criterion")}</span><span>{t(l, "tadmin.max")}</span><span>{t(l, "tadmin.weight")}</span><span></span>
            </div>
            <For
                each={move || rows.get().into_iter().enumerate().collect::<Vec<_>>()}
                key={|(i, r)| (*i, r.0)}
                children=move |(i, (k, c))| {
                    let upd = move |f: &dyn Fn(&mut CriterionInput)| rows.update(|v| { if let Some(x) = v.iter_mut().find(|x| x.0 == k) { f(&mut x.1); } });
                    view! {
                        <div class="crit-row">
                            <input class="input input--sm" aria-label=tf(l, "tadmin.criterion_n", &[&(i + 1).to_string()]) value=c.title.clone() disabled=frozen
                                on:input=move |ev| { let v = event_target_value(&ev); upd(&|x| x.title = v.clone()); } />
                            <input class="input input--sm" type="number" min="1" max="100" aria-label=t(l, "tadmin.max") value=c.max_score.to_string() disabled=frozen
                                on:input=move |ev| { let v = event_target_value(&ev).parse().unwrap_or(5); upd(&|x| x.max_score = v); } />
                            <input class="input input--sm" type="number" min="0" max="10" step="0.5" aria-label=t(l, "tadmin.weight") value=format!("{}", c.weight) disabled=frozen
                                on:input=move |ev| { let v = event_target_value(&ev).parse().unwrap_or(1.0); upd(&|x| x.weight = v); } />
                            <span class="crit-row__btns">
                                <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "common.move_up") disabled=move || frozen || i == 0 on:click=move |_| rows.update(|v| { if i > 0 { v.swap(i, i - 1) } })><Icon name="arrow-up" class="icon--16" /></button>
                                <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "common.move_down") disabled={move || frozen || i + 1 >= rows.get().len()} on:click=move |_| rows.update(|v| { if i + 1 < v.len() { v.swap(i, i + 1) } })><Icon name="arrow-down" class="icon--16" /></button>
                                <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "common.remove") disabled={move || frozen || rows.get().len() <= 1} on:click=move |_| rows.update(|v| { if v.len() > 1 { v.remove(i); } })><Icon name="x" class="icon--16" /></button>
                            </span>
                        </div>
                    }
                }
            />
            <div class="actions mt-3">
                {(!frozen).then(|| view! {
                    <button class="btn btn--ghost btn--sm" type="button" disabled={move || rows.get().len() >= 20}
                        on:click=move |_| { let k = next.get_untracked(); next.set(k + 1); rows.update(|v| v.push((k, CriterionInput { title: String::new(), max_score: 5, weight: 1.0 }))); }>
                        <Icon name="plus" class="icon--16" />{t(l, "tadmin.add_criterion")}
                    </button>
                })}
                <button class="btn btn--primary btn--sm" type="button" on:click=save>{t(l, "common.save")}</button>
                <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| cancel.set(None)>{t(l, "common.cancel")}</button>
            </div>
            <ActionError value=action.value() />
        </div>
    }
}
