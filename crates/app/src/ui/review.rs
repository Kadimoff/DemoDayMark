//! Mentor review queue and rubric review page.

use super::tasks::SubmissionCard;
use super::{use_lang, ActionError, AppFrame, ErrorBox, Loading, PageHead};
use crate::api::*;
use crate::i18n::{t, Lang};
use crate::types::*;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

#[component]
fn QueueList(items: Vec<QueueItem>, empty: &'static str) -> impl IntoView {
    let l = use_lang();
    if items.is_empty() {
        return view! { <p class="muted">{t(l, empty)}</p> }.into_any();
    }
    view! {
        <ul class="list">
            {items
                .into_iter()
                .map(|q| {
                    let dec = q.decision.clone();
                    view! {
                        <li class="row">
                            <a class="row-main" href=format!("/review/{}", q.submission_id)>
                                <span class="row-title">{q.task_title}</span>
                                <span class="row-meta muted">{format!("{}, v{}, {}", q.owner, q.version, q.at)}</span>
                            </a>
                            <span class="row-side">
                                {q.late.then(|| view! { <span class="badge st-overdue">{t(l, "tasks.late")}</span> })}
                                {dec.map(|d| {
                                    let k = format!("st.{d}");
                                    view! { <span class=format!("badge st-{d}")>{t(l, &k)}</span> }
                                })}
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
pub fn QueueView() -> impl IntoView {
    let l = use_lang();
    let verify = ServerAction::<VerifyPractical>::new();
    let data = Resource::new(move || verify.version().get(), |_| get_review_queue());
    view! {
        <AppFrame>
            <PageHead title=t(l, "review.title") sub=t(l, "review.sub") />
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(q) => {
                            let n = q.waiting.len();
                            view! {
                                <div class="grid2 grid-wide-left">
                                    <section class="card">
                                        <h2>{format!("{} ({n})", t(l, "review.waiting"))}</h2>
                                        <QueueList items=q.waiting.clone() empty="review.empty" />
                                    </section>
                                    <section class="card">
                                        <h2>{t(l, "review.my_teams")}</h2>
                                        <ul class="list">
                                            {q.teams.iter().map(|(id, n)| view! {
                                                <li class="row"><a class="row-main" href=format!("/teams/{id}")>{n.clone()}</a></li>
                                            }).collect_view()}
                                        </ul>
                                    </section>
                                </div>
                                <section class="card">
                                    <h2>{t(l, "review.practicals")}</h2>
                                    {if q.practicals.is_empty() {
                                        view! { <p class="muted">{t(l, "review.no_practicals")}</p> }.into_any()
                                    } else {
                                        view! {
                                            <ul class="list">
                                                {q.practicals.iter().map(|p| {
                                                    let (uid, mid) = (p.user_id, p.module_id);
                                                    view! {
                                                        <li class="practical-item">
                                                            <p><strong>{p.user_name.clone()}</strong>": "{p.module_title.clone()}<span class="muted small">{format!(" {}", p.at)}</span></p>
                                                            <p class="pre">{p.text.clone()}</p>
                                                            {p.url.clone().map(|u| view! { <p><a href=u.clone() target="_blank" rel="noopener noreferrer">{u.clone()}</a></p> })}
                                                            <div class="btnrow">
                                                                <button class="btn btn-small btn-primary" type="button"
                                                                    on:click=move |_| { verify.dispatch(VerifyPractical { user_id: uid, module_id: mid, approve: true }); }>
                                                                    {t(l, "review.verify")}
                                                                </button>
                                                                <button class="btn btn-small" type="button"
                                                                    on:click=move |_| { verify.dispatch(VerifyPractical { user_id: uid, module_id: mid, approve: false }); }>
                                                                    {t(l, "review.send_back")}
                                                                </button>
                                                            </div>
                                                        </li>
                                                    }
                                                }).collect_view()}
                                            </ul>
                                            <ActionError value=verify.value() />
                                        }.into_any()
                                    }}
                                </section>
                                <section class="card">
                                    <h2>{t(l, "review.recent")}</h2>
                                    <QueueList items=q.done.clone() empty="review.none_done" />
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
pub fn ReviewView() -> impl IntoView {
    let l = use_lang();
    let params = use_params_map();
    let sid = move || {
        params
            .read()
            .get("id")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0)
    };
    let act = ServerAction::<SubmitReview>::new();
    let data = Resource::new(
        move || (sid(), act.version().get()),
        |(id, _)| get_review(id),
    );
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(r) => review_body(l, r, act).into_any(),
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}

fn review_body(l: Lang, r: ReviewPage, act: ServerAction<SubmitReview>) -> impl IntoView {
    let submission_id = r.submission.id;
    let crit = r.criteria.clone();
    let scores = RwSignal::new(crit.iter().map(|c| (c.id, -1i32)).collect::<Vec<_>>());
    let comment = RwSignal::new(String::new());
    let send = move |accept: bool| {
        let s: Vec<ScoreInput> = scores
            .get_untracked()
            .into_iter()
            .filter(|(_, v)| *v >= 0)
            .map(|(criterion_id, score)| ScoreInput {
                criterion_id,
                score,
            })
            .collect();
        act.dispatch(SubmitReview {
            submission_id,
            scores: s,
            comment: comment.get_untracked(),
            accept,
        });
    };
    view! {
        <p class="crumbs"><a href="/review">{t(l, "review.title")}</a></p>
        <PageHead title=r.task_title.clone() sub=format!("{}: {}", t(l, "review.owner"), r.owner) />
        <div class="grid2 grid-wide-left">
            <section class="card">
                <h2>{t(l, "review.submission")}</h2>
                <SubmissionCard s=r.submission.clone() />
                {(!r.task_description.is_empty()).then(|| view! {
                    <details class="small">
                        <summary>{t(l, "task.about")}</summary>
                        <p class="pre">{r.task_description.clone()}</p>
                    </details>
                })}
            </section>
            <section class="card">
                <h2>{t(l, "review.score")}</h2>
                {if r.can_review {
                    view! {
                        <form class="form" on:submit=move |ev| ev.prevent_default()>
                            {crit.into_iter().enumerate().map(|(i, c)| {
                                let fid = format!("crit-{}", c.id);
                                let fid2 = fid.clone();
                                view! {
                                    <label class="field" for=fid2>
                                        <span>{format!("{} (0..{})", c.title, c.max_score)}</span>
                                        <select id=fid required on:change=move |ev| {
                                            let v = event_target_value(&ev).parse::<i32>().unwrap_or(-1);
                                            scores.update(|s| { if i < s.len() { s[i].1 = v; } });
                                        }>
                                            <option value="-1">{t(l, "review.pick")}</option>
                                            {(0..=c.max_score).map(|v| view! { <option value=v.to_string()>{v}</option> }).collect_view()}
                                        </select>
                                    </label>
                                }
                            }).collect_view()}
                            <label class="field">
                                <span>{t(l, "review.comment")}</span>
                                <textarea rows="5" bind:value=comment></textarea>
                            </label>
                            <ActionError value=act.value() />
                            <div class="btnrow">
                                <button class="btn btn-primary" type="button" on:click=move |_| send(true)>{t(l, "review.accept")}</button>
                                <button class="btn" type="button" on:click=move |_| send(false)>{t(l, "review.revise")}</button>
                            </div>
                        </form>
                    }.into_any()
                } else {
                    view! { <p class="muted">{t(l, "review.already")}</p> }.into_any()
                }}
            </section>
        </div>
        {(!r.history.is_empty()).then(|| view! {
            <section class="card">
                <h2>{t(l, "review.history")}</h2>
                {r.history.into_iter().map(|s| view! { <SubmissionCard s /> }).collect_view()}
            </section>
        })}
    }
}
