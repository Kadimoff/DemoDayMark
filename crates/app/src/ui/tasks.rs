//! Tasks: list, task page with hand-in, mentor review and history.

use super::learn::TaskList;
use super::{
    pct, use_lang, ActionError, AppFrame, Avatar, Crumbs, Due, Empty, ErrorBox, Icon, Loading,
    PageHead, StatusBadge,
};
use crate::api::*;
use crate::i18n::{t, tf, Lang};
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
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(rows) => {
                            let (open, closed): (Vec<TaskRow>, Vec<TaskRow>) =
                                rows.into_iter().partition(|r| r.status != "accepted");
                            let sub = tf(l, "tasks.sub_n", &[&open.len().to_string(), &closed.len().to_string()]);
                            view! {
                                <PageHead title=t(l, "tasks.title") sub=sub />
                                <div class="cols">
                                    <section class="card" aria-labelledby="h-open">
                                        <div class="card__head"><h2 class="card__title" id="h-open">{t(l, "tasks.open")}</h2><span class="card__sub mono">{open.len()}</span></div>
                                        <TaskList rows=open empty_key="tasks.none_open" />
                                    </section>
                                    <section class="card" aria-labelledby="h-closed">
                                        <div class="card__head"><h2 class="card__title" id="h-closed">{t(l, "tasks.closed")}</h2><span class="card__sub mono">{closed.len()}</span></div>
                                        <TaskList rows=closed empty_key="tasks.none_closed" />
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

/// Read-only rubric scores of a review (pips filled up to the score).
#[component]
pub fn RubricScores(scores: Vec<(String, i32, i32)>) -> impl IntoView {
    view! {
        <div class="rubric">
            {scores.into_iter().map(|(name, v, max)| view! {
                <div class="rubric__row">
                    <span class="rubric__name">{name.clone()}</span>
                    <span class="rubric__score"><b>{v}</b>{format!(" / {max}")}</span>
                    <div class="rubric__scale" role="img" aria-label=format!("{name}: {v} / {max}")>
                        {(0..=max).map(|k| view! {
                            <span class={if k > 0 && k < v { "rubric__pip rubric__pip--filled" } else { "rubric__pip" }} aria-pressed=(k == v).to_string()>{k}</span>
                        }).collect_view()}
                    </div>
                </div>
            }).collect_view()}
        </div>
    }
}

/// One hand-in with its files and links (no reviews).
#[component]
pub fn HandIn(s: SubmissionDto) -> impl IntoView {
    let l = use_lang();
    view! {
        <div class="handin">
            {s.link.clone().map(|u| view! {
                <a class="attach" href=u.clone() target="_blank" rel="noopener noreferrer"><Icon name="link" /><span class="attach__name">{u.clone()}</span></a>
            })}
            {s.file_name.clone().map(|f| view! {
                <a class="attach" href=format!("/files/{}", s.id) rel="external">
                    <Icon name="file-text" />
                    <span class="attach__name">{f}</span>
                    {s.file_size.map(|z| view! { <span class="meta attach__size">{format!("{} KB", (z / 1024).max(1))}</span> })}
                </a>
            })}
            {s.body.clone().map(|b| view! { <p class="rubric__comment pre">{b}</p> })}
            <p class="meta">
                {tf(l, "task.handin_by", &[&s.by, &s.version.to_string(), &s.at])}
                {s.late.then(|| view! { <span class="t-time">{format!(", {}", t(l, "tasks.late"))}</span> })}
            </p>
        </div>
    }
}

/// Latest review of a hand-in: rubric pips, total and the comment.
#[component]
pub fn ReviewCard(r: ReviewDto) -> impl IntoView {
    let l = use_lang();
    let sum: i32 = r.scores.iter().map(|x| x.1).sum();
    let max: i32 = r.scores.iter().map(|x| x.2).sum();
    let dec = format!("st.{}", r.decision);
    view! {
        <div class="review-head">
            <Avatar name=r.reviewer.clone() />
            <div class="min0">
                <h2 class="card__title">{t(l, "task.review")}</h2>
                <p class="meta">{format!("{}, {}", r.reviewer, r.at)}</p>
            </div>
            <span class=format!("status {} review-head__st", super::status_class(&r.decision))>{t(l, &dec)}</span>
        </div>
        {(!r.scores.is_empty()).then(|| view! {
            <RubricScores scores=r.scores.clone() />
            <div class="rubric__total">
                <span class="t-2">{t(l, "rank.total")}</span>
                <span class="mono"><b class="total-figure">{sum}</b>{format!(" / {max}")}{r.total.map(|x| format!(", {}", pct(x)))}</span>
            </div>
        })}
        {(!r.comment.is_empty()).then(|| view! { <p class="rubric__comment pre mt-4">{r.comment.clone()}</p> })}
    }
}

/// Timeline of hand-ins and reviews, newest first.
#[component]
pub fn HistoryTimeline(subs: Vec<SubmissionDto>) -> impl IntoView {
    let l = use_lang();
    if subs.is_empty() {
        return view! { <Empty icon="clock" title=t(l, "task.no_history") /> }.into_any();
    }
    view! {
        <ol class="timeline">
            {subs.into_iter().flat_map(|s| {
                let mut items = Vec::new();
                for r in &s.reviews {
                    let dot = if r.decision == "accepted" { "timeline__dot--pos" } else { "timeline__dot--neg" };
                    let dec = format!("st.{}", r.decision);
                    let total = r.total.map(|x| format!(", {}", pct(x))).unwrap_or_default();
                    items.push(view! {
                        <li class="timeline__item">
                            <span class=format!("timeline__dot {dot}")></span>
                            <span class="timeline__body">
                                <span>{format!("{}: {}{total}", r.reviewer, t(l, &dec))}</span>
                                <span class="timeline__when">{r.at.clone()}</span>
                            </span>
                        </li>
                    }.into_any());
                }
                items.push(view! {
                    <li class="timeline__item">
                        <span class="timeline__dot timeline__dot--accent"></span>
                        <span class="timeline__body">
                            <span>{tf(l, "task.hist_handin", &[&s.by, &s.version.to_string()])}{s.late.then(|| format!(", {}", t(l, "tasks.late")))}</span>
                            <span class="timeline__when">{s.at.clone()}</span>
                        </span>
                    </li>
                }.into_any());
                items
            }).collect_view()}
        </ol>
    }
    .into_any()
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
    let staff = tp.status.is_empty();
    let status = if tp.overdue {
        "overdue".to_string()
    } else {
        tp.status.clone()
    };
    let is_submitted = tp.status == "submitted";
    let is_accepted = tp.status == "accepted";
    let latest_review = tp
        .submissions
        .first()
        .and_then(|s| s.reviews.first().cloned());
    let latest_sub = tp.submissions.first().cloned();
    let attempt = tp.submissions.first().map(|s| s.version + 1).unwrap_or(1);
    let max_total: i32 = tp.criteria.iter().map(|c| c.max_score).sum();
    let back = if staff {
        ("/admin/tasks", "tadmin.title")
    } else {
        ("/tasks", "tasks.title")
    };
    view! {
        <Crumbs items=vec![(back.0.into(), t(l, back.1).into()), (String::new(), tp.title.clone())] />
        <div class="page-head page-head--task">
            <div class="page-head__text">
                <h1 class="page-title">{tp.title.clone()}</h1>
                <div class="task-meta">
                    {(!staff).then(|| view! { <StatusBadge status=status.clone() /> })}
                    <Due text=if tp.due.is_empty() { t(l, "task.no_due").to_string() } else { tp.due.clone() } soon=tp.soon || tp.overdue />
                    <span><Icon name=if tp.assignee_kind == "team" { "users" } else { "user" } />{t(l, &assignee_key)}{(!tp.owner_label.is_empty()).then(|| format!(": {}", tp.owner_label))}</span>
                    <span><Icon name="target" />{tf(l, "task.weight_n", &[&format!("{}", tp.weight)])}</span>
                </div>
            </div>
            {tp.can_edit.then(|| view! {
                <div class="page-actions"><a class="btn btn--secondary" href=format!("/admin/tasks?edit={task_id}")><Icon name="pencil" class="icon--16" />{t(l, "common.edit")}</a></div>
            })}
        </div>
        <div class="cols cols--side">
            <div class="stack">
                <section class="card" aria-labelledby="h-desc">
                    <h2 class="card__title mb-3" id="h-desc">{t(l, "task.about")}</h2>
                    <div class="prose"><p class="pre">{if tp.description.is_empty() { t(l, "task.no_desc").to_string() } else { tp.description.clone() }}</p></div>
                    <hr class="divider" />
                    <dl class="kv">
                        {(!tp.created_by.is_empty()).then(|| view! { <dt>{t(l, "task.given_by")}</dt><dd>{format!("{}, {}", tp.created_by, tp.created_at)}</dd> })}
                        {(!tp.mentors.is_empty()).then(|| view! { <dt>{t(l, "team.mentors")}</dt><dd>{tp.mentors.join(", ")}</dd> })}
                        <dt>{t(l, "task.kind")}</dt><dd>{t(l, &sk_key)}</dd>
                        {(!tp.criteria.is_empty()).then(|| view! {
                            <dt>{t(l, "task.rubric")}</dt>
                            <dd>{tp.criteria.iter().map(|c| format!("{} ({})", c.title, c.max_score)).collect::<Vec<_>>().join(", ")}</dd>
                            <dt>{t(l, "task.max_total")}</dt><dd class="mono">{max_total}</dd>
                        })}
                    </dl>
                </section>
                {if staff {
                    view! {
                        <section class="card">
                            <p class="t-2 fs-14">{t(l, "task.staff_view")}</p>
                            <div class="actions"><a class="btn btn--secondary" href="/review"><Icon name="inbox" class="icon--16" />{t(l, "nav.review")}</a></div>
                        </section>
                    }
                        .into_any()
                } else {
                    view! {
                        <section class="card" aria-labelledby="h-sub">
                            <div class="card__head">
                                <h2 class="card__title" id="h-sub">{t(l, "task.handin")}</h2>
                                {tp.can_submit.then(|| view! { <span class="card__sub">{tf(l, "task.attempt", &[&attempt.to_string()])}</span> })}
                            </div>
                            {tp.can_start.then(|| view! {
                                <div class="notice notice-soft">
                                    <p>{t(l, "task.start_hint")}</p>
                                    <button class="btn btn--secondary btn--sm" type="button" on:click=move |_| { start.dispatch(StartTask { task_id }); }>{t(l, "task.start")}</button>
                                </div>
                                <ActionError value=start.value() />
                            })}
                            {upload_err.map(|k| view! { <p class="field__error" role="alert">{t(l, &k)}</p> })}
                            {if tp.can_submit {
                                let show_link = kind == "link" || kind == "any";
                                let show_text = kind == "text" || kind == "any";
                                let show_file = kind == "file" || kind == "any";
                                view! {
                                    {(show_link || show_text).then(|| view! {
                                        <ActionForm action=submit attr:class="submit-form">
                                            <input type="hidden" name="task_id" value=task_id.to_string() />
                                            {show_link.then(|| view! {
                                                <label class="field">
                                                    <span class="field__label">{t(l, "task.link")}</span>
                                                    <input class="input" name="link" type="url" inputmode="url" placeholder="https://" required=kind == "link" />
                                                </label>
                                            })}
                                            {show_text.then(|| view! {
                                                <label class="field">
                                                    <span class="field__label">{t(l, "task.text")}</span>
                                                    <textarea class="textarea" name="body" rows="5" required=kind == "text"></textarea>
                                                </label>
                                            })}
                                            <ActionError value=submit.value() />
                                            <div><button class="btn btn--primary" type="submit"><Icon name="send" class="icon--16" />{t(l, "task.submit")}</button></div>
                                        </ActionForm>
                                    })}
                                    {show_file.then(|| view! {
                                        <form class="submit-form upload" method="post" enctype="multipart/form-data" action=format!("/upload/task/{task_id}")>
                                            <div class="field">
                                                <span class="field__label">{t(l, "task.file")}</span>
                                                <label class="dropzone">
                                                    <Icon name="upload" />
                                                    <span>{t(l, "task.file_pick")}</span>
                                                    <input class="dropzone__input" name="file" type="file" required accept=".pdf,.png,.jpg,.jpeg,.zip,.pptx,.docx,.xlsx,.txt,.md" />
                                                    <span class="meta">{tf(l, "task.file_hint", &[&tp.max_upload_mb.to_string()])}</span>
                                                </label>
                                            </div>
                                            <div><button class="btn btn--secondary" type="submit"><Icon name="upload" class="icon--16" />{t(l, "task.upload")}</button></div>
                                        </form>
                                    })}
                                }
                                    .into_any()
                            } else if is_submitted {
                                view! {
                                    <p class="t-2 fs-14">{t(l, "task.waiting_review")}</p>
                                    {latest_sub.clone().map(|s| view! { <HandIn s /> })}
                                }
                                    .into_any()
                            } else if is_accepted {
                                view! { <p class="notice notice-ok"><Icon name="check" />{t(l, "task.accepted_note")}</p> }.into_any()
                            } else {
                                view! { <p class="meta">{t(l, "task.no_submit")}</p> }.into_any()
                            }}
                        </section>
                    }
                        .into_any()
                }}
            </div>
            <div class="stack">
                {latest_review.map(|r| view! { <section class="card" aria-label=t(l, "task.review")><ReviewCard r /></section> })}
                {(!staff).then(|| view! {
                    <section class="card" aria-labelledby="h-hist">
                        <h2 class="card__title mb-4" id="h-hist">{t(l, "task.history")}</h2>
                        <HistoryTimeline subs=tp.submissions.clone() />
                    </section>
                })}
                {(!staff && tp.submissions.len() > 1).then(|| view! {
                    <section class="card" aria-labelledby="h-prev">
                        <h2 class="card__title mb-3" id="h-prev">{t(l, "task.versions")}</h2>
                        <div class="stack stack--tight">
                            {tp.submissions.iter().skip(1).cloned().map(|s| view! { <HandIn s /> }).collect_view()}
                        </div>
                    </section>
                })}
            </div>
        </div>
    }
}
