//! Tasks: list, task page, hand-in.

use super::learn::TaskList;
use super::{pct, use_lang, ActionError, AppFrame, ErrorBox, Loading, PageHead, StatusBadge};
use crate::api::*;
use crate::i18n::{t, Lang};
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;
use leptos_router::hooks::{use_params_map, use_query_map};

#[component]
pub fn TasksView() -> impl IntoView {
    let l = use_lang();
    let data = Resource::new(|| (), |_| get_my_tasks());
    view! {
        <AppFrame>
            <PageHead title=t(l, "tasks.title") sub=t(l, "tasks.sub") />
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(rows) => {
                            let (open, closed): (Vec<TaskRow>, Vec<TaskRow>) =
                                rows.into_iter().partition(|r| r.status != "accepted");
                            view! {
                                <section class="card">
                                    <h2>{t(l, "tasks.open")}</h2>
                                    <TaskList rows=open />
                                </section>
                                <section class="card">
                                    <h2>{t(l, "tasks.closed")}</h2>
                                    <TaskList rows=closed empty_key="tasks.none_closed" />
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
pub fn SubmissionCard(s: SubmissionDto) -> impl IntoView {
    let l = use_lang();
    view! {
        <article class="sub">
            <header class="sub-head">
                <strong>{format!("v{}", s.version)}</strong>
                <span class="muted">{format!("{}, {}", s.by, s.at)}</span>
                {s.late.then(|| view! { <span class="badge st-overdue">{t(l, "tasks.late")}</span> })}
            </header>
            {s.link.clone().map(|u| view! { <p><a href=u.clone() target="_blank" rel="noopener noreferrer">{u.clone()}</a></p> })}
            {s.body.clone().map(|b| view! { <p class="pre">{b}</p> })}
            {s.file_name.clone().map(|f| view! {
                <p><a href=format!("/files/{}", s.id)>{f}</a>
                {s.file_size.map(|z| view! { <span class="muted small">{format!(" ({} KB)", z / 1024)}</span> })}</p>
            })}
            {s.reviews.iter().map(|r| {
                let dec = format!("st.{}", r.decision);
                view! {
                    <div class=format!("review rv-{}", r.decision)>
                        <p>
                            <span class=format!("badge st-{}", r.decision)>{t(l, &dec)}</span>
                            {r.total.map(|x| view! { <strong class="score">{pct(x)}</strong> })}
                            <span class="muted small">{format!(" {}, {}", r.reviewer, r.at)}</span>
                        </p>
                        {(!r.scores.is_empty()).then(|| view! {
                            <ul class="scores">
                                {r.scores.iter().map(|(c, sc, mx)| view! {
                                    <li><span>{c.clone()}</span><span class="num">{format!("{sc}/{mx}")}</span></li>
                                }).collect_view()}
                            </ul>
                        })}
                        {(!r.comment.is_empty()).then(|| view! { <p class="pre">{r.comment.clone()}</p> })}
                    </div>
                }
            }).collect_view()}
        </article>
    }
}

#[component]
pub fn TaskView() -> impl IntoView {
    let l = use_lang();
    let params = use_params_map();
    let query = use_query_map();
    let id = move || {
        params
            .read()
            .get("id")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0)
    };
    let start = ServerAction::<StartTask>::new();
    let submit = ServerAction::<SubmitTask>::new();
    let data = Resource::new(
        move || (id(), start.version().get(), submit.version().get()),
        |(id, ..)| get_task(id),
    );
    let upload_err = move || query.read().get("upload_error");
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(tp) => task_body(l, tp, start, submit, upload_err()).into_any(),
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn task_body(
    l: Lang,
    tp: TaskPage,
    start: ServerAction<StartTask>,
    submit: ServerAction<SubmitTask>,
    upload_err: Option<String>,
) -> impl IntoView {
    let task_id = tp.id;
    let kind = tp.submission_kind.clone();
    let assignee_key = format!("assign.{}", tp.assignee_kind);
    let sk_key = format!("sk.{}", tp.submission_kind);
    let status = tp.status.clone();
    let staff = tp.status.is_empty();
    let is_submitted = tp.status == "submitted";
    let is_accepted = tp.status == "accepted";
    view! {
        <p class="crumbs"><a href="/tasks">{t(l, "tasks.title")}</a></p>
        <PageHead title=tp.title.clone()>
            {(!staff).then(|| view! { <StatusBadge status=status.clone() /> })}
            {tp.overdue.then(|| view! { <span class="badge st-overdue">{t(l, "st.overdue")}</span> })}
        </PageHead>
        <div class="grid2 grid-wide-left">
            <section class="card">
                <h2>{t(l, "task.about")}</h2>
                <p class="pre">{tp.description.clone()}</p>
                <dl class="facts">
                    <dt>{t(l, "tasks.due")}</dt>
                    <dd>{if tp.due.is_empty() { t(l, "task.no_due").to_string() } else { tp.due.clone() }}</dd>
                    <dt>{t(l, "task.assignee")}</dt>
                    <dd>{t(l, &assignee_key)}{(!tp.owner_label.is_empty()).then(|| format!(": {}", tp.owner_label))}</dd>
                    <dt>{t(l, "task.weight")}</dt>
                    <dd>{format!("{}", tp.weight)}</dd>
                    <dt>{t(l, "task.kind")}</dt>
                    <dd>{t(l, &sk_key)}</dd>
                </dl>
                {(!tp.criteria.is_empty()).then(|| view! {
                    <h3>{t(l, "task.rubric")}</h3>
                    <ul class="scores">
                        {tp.criteria.iter().map(|c| view! {
                            <li><span>{c.title.clone()}</span><span class="num muted">{format!("0..{}, x{}", c.max_score, c.weight)}</span></li>
                        }).collect_view()}
                    </ul>
                })}
            </section>
            <section class="card">
                <h2>{t(l, "task.handin")}</h2>
                {tp.can_start.then(|| view! {
                    <p>
                        <button class="btn" type="button" on:click=move |_| { start.dispatch(StartTask { task_id }); }>
                            {t(l, "task.start")}
                        </button>
                    </p>
                    <ActionError value=start.value() />
                })}
                {upload_err.map(|k| view! { <p class="form-error" role="alert">{t(l, &k)}</p> })}
                {if tp.can_submit {
                    let show_link = kind == "link" || kind == "any";
                    let show_text = kind == "text" || kind == "any";
                    let show_file = kind == "file" || kind == "any";
                    view! {
                        {(show_link || show_text).then(|| view! {
                            <ActionForm action=submit attr:class="form">
                                <input type="hidden" name="task_id" value=task_id.to_string() />
                                {show_link.then(|| view! {
                                    <label class="field">
                                        <span>{t(l, "task.link")}</span>
                                        <input name="link" type="url" placeholder="https://" required=kind == "link" />
                                    </label>
                                })}
                                {show_text.then(|| view! {
                                    <label class="field">
                                        <span>{t(l, "task.text")}</span>
                                        <textarea name="body" rows="5" required=kind == "text"></textarea>
                                    </label>
                                })}
                                <ActionError value=submit.value() />
                                <button class="btn btn-primary" type="submit">{t(l, "task.submit")}</button>
                            </ActionForm>
                        })}
                        {show_file.then(|| view! {
                            <form class="form upload" method="post" enctype="multipart/form-data" action=format!("/upload/task/{task_id}")>
                                <label class="field">
                                    <span>{t(l, "task.file")}</span>
                                    <input name="file" type="file" required accept=".pdf,.png,.jpg,.jpeg,.zip,.pptx,.docx,.xlsx,.txt,.md" />
                                    <small class="muted">{format!("{} {} MB", t(l, "task.file_hint"), tp.max_upload_mb)}</small>
                                </label>
                                <button class="btn" type="submit">{t(l, "task.upload")}</button>
                            </form>
                        })}
                    }
                        .into_any()
                } else if staff {
                    view! { <p class="muted">{t(l, "task.staff_view")}</p> }.into_any()
                } else if is_submitted {
                    view! { <p class="muted">{t(l, "task.waiting_review")}</p> }.into_any()
                } else if is_accepted {
                    view! { <p class="notice notice-ok">{t(l, "task.accepted_note")}</p> }.into_any()
                } else {
                    view! { <p class="muted">{t(l, "task.no_submit")}</p> }.into_any()
                }}
            </section>
        </div>
        <section class="card">
            <h2>{t(l, "task.history")}</h2>
            {if tp.submissions.is_empty() {
                view! { <p class="muted">{t(l, "task.no_history")}</p> }.into_any()
            } else {
                tp.submissions.into_iter().map(|s| view! { <SubmissionCard s /> }).collect_view().into_any()
            }}
        </section>
    }
}
