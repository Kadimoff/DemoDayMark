//! Mentor review queue and rubric review page.

use super::tasks::{HandIn, HistoryTimeline, ReviewCard};
use super::{
    pct, use_lang, ActionError, AppFrame, Avatar, Crumbs, Empty, ErrorBox, Icon, Loading,
    PageHead,
};
use crate::api::*;
use crate::i18n::{t, tf, Lang};
use crate::types::*;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

/// "2 saat", "3 gün" for waiting times.
fn wait_text(l: Lang, h: i64) -> String {
    if h < 1 {
        t(l, "review.just_now").to_string()
    } else if h < 48 {
        tf(l, "review.hours", &[&h.to_string()])
    } else {
        tf(l, "review.days", &[&(h / 24).to_string()])
    }
}

fn kinds_text(l: Lang, k: (bool, bool, bool)) -> String {
    let mut v = Vec::new();
    if k.0 {
        v.push(t(l, "sk.link"));
    }
    if k.1 {
        v.push(t(l, "sk.text"));
    }
    if k.2 {
        v.push(t(l, "sk.file"));
    }
    v.join(", ")
}

#[component]
fn QueueRows(items: Vec<QueueItem>, current: Option<i64>, empty: &'static str) -> impl IntoView {
    let l = use_lang();
    if items.is_empty() {
        return view! { <Empty icon="inbox" title=t(l, empty) /> }.into_any();
    }
    view! {
        {items.into_iter().map(|q| {
            let old = q.waiting_h >= 48 && q.decision.is_none();
            let meta = format!(
                "{}, {}. {}{}",
                q.owner,
                q.by,
                kinds_text(l, q.kinds),
                if q.version > 1 { format!(", {}", tf(l, "review.attempt", &[&q.version.to_string()])) } else { String::new() }
            );
            let dec = q.decision.clone();
            view! {
                <a class="queue-row" href=format!("/review/{}", q.submission_id) aria-current=(current == Some(q.submission_id)).then_some("true")>
                    <Avatar name=q.owner.clone() team=true />
                    <span class="min0">
                        <span class="queue-title">{q.task_title.clone()}</span>
                        <br />
                        <span class="meta">{meta}</span>
                    </span>
                    <span class="queue-row__end">
                        {match dec {
                            Some(d) => {
                                let k = format!("st.{d}");
                                view! { <span class=format!("status {}", super::status_class(&d))>{t(l, &k)}</span> }.into_any()
                            }
                            None => view! { <span class=if old { "due due--soon" } else { "due" }><Icon name="clock" />{wait_text(l, q.waiting_h)}</span> }.into_any(),
                        }}
                        {q.late.then(|| view! { <span class="status status--late">{t(l, "tasks.late")}</span> })}
                    </span>
                </a>
            }
        }).collect_view()}
    }
    .into_any()
}

#[component]
pub fn QueueView() -> impl IntoView {
    let l = use_lang();
    let verify = ServerAction::<VerifyPractical>::new();
    let old_only = RwSignal::new(false);
    let data = Resource::new(move || verify.version().get(), |_| get_review_queue());
    view! {
        <AppFrame>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(q) => {
                            let n = q.waiting.len();
                            let oldest = q.waiting.iter().map(|x| x.waiting_h).max().unwrap_or(0);
                            let n_old = q.waiting.iter().filter(|x| x.waiting_h >= 48).count();
                            let sub = if n == 0 { t(l, "review.sub_empty").to_string() } else { tf(l, "review.sub_n", &[&n.to_string(), &wait_text(l, oldest)]) };
                            let waiting = q.waiting.clone();
                            view! {
                                <PageHead title=t(l, "review.title") sub=sub>
                                    <div class="seg" role="group" aria-label=t(l, "review.filter")>
                                        <button class="seg__btn" type="button" aria-pressed=move || (!old_only.get()).to_string() on:click=move |_| old_only.set(false)>{tf(l, "review.f_all", &[&n.to_string()])}</button>
                                        <button class="seg__btn" type="button" aria-pressed=move || old_only.get().to_string() on:click=move |_| old_only.set(true)>{tf(l, "review.f_old", &[&n_old.to_string()])}</button>
                                    </div>
                                </PageHead>
                                <div class="cols cols--half">
                                    <div class="stack">
                                        <section class="card card--flush" aria-label=t(l, "review.waiting")>
                                            {move || {
                                                let items: Vec<QueueItem> = waiting.iter().filter(|x| !old_only.get() || x.waiting_h >= 48).cloned().collect();
                                                view! { <QueueRows items current=None empty="review.empty" /> }
                                            }}
                                        </section>
                                        <section class="card" aria-labelledby="h-mine">
                                            <div class="card__head"><h2 class="card__title" id="h-mine">{t(l, "review.my_teams")}</h2><span class="card__sub mono">{q.teams.len()}</span></div>
                                            {if q.teams.is_empty() {
                                                view! { <Empty icon="users" title=t(l, "review.no_teams") /> }.into_any()
                                            } else {
                                                view! {
                                                    <div class="list">
                                                        {q.teams.iter().map(|(id, name, share)| view! {
                                                            <a class="list__row list__row--compact" href=format!("/teams/{id}")>
                                                                <Avatar name=name.clone() team=true class="avatar--sm" />
                                                                <span class="list__main">
                                                                    <span class="list__title list__title--sm">{name.clone()}</span>
                                                                    <span class="progress progress--thin progress--short"><span class="progress__fill" style=format!("--p:{:.0}", share * 100.0)></span></span>
                                                                </span>
                                                                <span class="list__end mono t-2 fs-13">{pct(*share)}</span>
                                                            </a>
                                                        }).collect_view()}
                                                    </div>
                                                }.into_any()
                                            }}
                                        </section>
                                    </div>
                                    <div class="stack">
                                        <section class="card" aria-labelledby="h-prac">
                                            <div class="card__head"><h2 class="card__title" id="h-prac">{t(l, "review.practicals")}</h2><span class="card__sub mono">{q.practicals.len()}</span></div>
                                            {if q.practicals.is_empty() {
                                                view! { <Empty icon="circle-check-big" title=t(l, "review.no_practicals") /> }.into_any()
                                            } else {
                                                view! {
                                                    <div class="list">
                                                        {q.practicals.iter().map(|p| {
                                                            let (uid, mid) = (p.user_id, p.module_id);
                                                            view! {
                                                                <div class="practical-item">
                                                                    <p><span class="t-strong">{p.user_name.clone()}</span>{format!(": {}", p.module_title)}</p>
                                                                    <p class="meta">{p.at.clone()}</p>
                                                                    <p class="rubric__comment pre">{p.text.clone()}</p>
                                                                    {p.url.clone().map(|u| view! { <a class="attach" href=u.clone() target="_blank" rel="noopener noreferrer"><Icon name="link" /><span class="attach__name">{u.clone()}</span></a> })}
                                                                    <div class="actions">
                                                                        <button class="btn btn--primary btn--sm" type="button"
                                                                            on:click=move |_| { verify.dispatch(VerifyPractical { user_id: uid, module_id: mid, approve: true }); }>
                                                                            <Icon name="check" class="icon--16" />{t(l, "review.verify")}
                                                                        </button>
                                                                        <button class="btn btn--secondary btn--sm" type="button"
                                                                            on:click=move |_| { verify.dispatch(VerifyPractical { user_id: uid, module_id: mid, approve: false }); }>
                                                                            <Icon name="rotate-ccw" class="icon--16" />{t(l, "review.send_back")}
                                                                        </button>
                                                                    </div>
                                                                </div>
                                                            }
                                                        }).collect_view()}
                                                    </div>
                                                    <ActionError value=verify.value() />
                                                }.into_any()
                                            }}
                                        </section>
                                        <section class="card card--flush" aria-labelledby="h-recent">
                                            <div class="card__head"><h2 class="card__title" id="h-recent">{t(l, "review.recent")}</h2></div>
                                            <QueueRows items=q.done.clone() current=None empty="review.none_done" />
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
    let max_total: i32 = crit.iter().map(|c| c.max_score).sum();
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
    let total = move || scores.get().iter().map(|x| x.1.max(0)).sum::<i32>();
    let latest_review = r.submission.reviews.first().cloned();
    let meta = format!(
        "{}, {}, {}",
        r.owner,
        tf(l, "review.attempt", &[&r.submission.version.to_string()]),
        r.submission.at
    );
    view! {
        <Crumbs items=vec![("/review".into(), t(l, "review.title").into()), (String::new(), r.task_title.clone())] />
        <div class="cols cols--half">
            <div class="stack">
                <section class="card" aria-labelledby="h-work">
                    <p class="meta">{meta}</p>
                    <h1 class="card__title review-title" id="h-work">{r.task_title.clone()}</h1>
                    <HandIn s=r.submission.clone() />
                    {(!r.task_description.is_empty()).then(|| view! {
                        <details class="details">
                            <summary>{t(l, "task.about")}<Icon name="chevron-down" class="icon--16" /></summary>
                            <p class="pre t-2 fs-14">{r.task_description.clone()}</p>
                        </details>
                    })}
                    <div class="actions"><a class="btn btn--link btn--sm" href=format!("/tasks/{}", r.task_id)>{t(l, "review.open_task")}</a></div>
                </section>
                {(!r.history.is_empty()).then(|| view! {
                    <section class="card" aria-labelledby="h-hist">
                        <h2 class="card__title mb-4" id="h-hist">{t(l, "review.history")}</h2>
                        <HistoryTimeline subs=r.history.clone() />
                    </section>
                })}
            </div>
            <section class="card" aria-labelledby="h-check">
                {if r.can_review {
                    view! {
                        <h2 class="card__title mb-4" id="h-check">{t(l, "review.score")}</h2>
                        {if crit.is_empty() {
                            view! { <p class="meta mb-4">{t(l, "review.no_rubric")}</p> }.into_any()
                        } else {
                            view! {
                                <div class="rubric">
                                    {crit.into_iter().enumerate().map(|(i, c)| {
                                        let max = c.max_score;
                                        let name = c.title.clone();
                                        let cur = move || scores.get().get(i).map(|x| x.1).unwrap_or(-1);
                                        view! {
                                            <div class="rubric__row">
                                                <span class="rubric__name">{c.title.clone()}</span>
                                                <span class="rubric__score"><b>{move || { let v = cur(); if v < 0 { "0".to_string() } else { v.to_string() } }}</b>{format!(" / {max}")}</span>
                                                {(c.weight != 1.0).then(|| view! { <span class="rubric__desc">{tf(l, "review.weight", &[&format!("{}", c.weight)])}</span> })}
                                                <div class="rubric__scale" role="group" aria-label=name>
                                                    {(0..=max).map(|k| view! {
                                                        <button type="button"
                                                            class={move || if k > 0 && k < cur() { "rubric__pip rubric__pip--filled" } else { "rubric__pip" }}
                                                            aria-pressed=move || (cur() == k).to_string()
                                                            on:click=move |_| scores.update(|s| { if i < s.len() { s[i].1 = k; } })>
                                                            {k}
                                                        </button>
                                                    }).collect_view()}
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                                <div class="rubric__total">
                                    <span class="t-2">{t(l, "rank.total")}</span>
                                    <span class="mono"><b class="total-figure">{total}</b>{format!(" / {max_total}")}</span>
                                </div>
                            }.into_any()
                        }}
                        <label class="field mt-4">
                            <span class="field__label">{t(l, "review.comment")}</span>
                            <textarea class="textarea" rows="5" placeholder=t(l, "review.comment_ph") bind:value=comment></textarea>
                            <span class="field__hint">{t(l, "review.comment_hint")}</span>
                        </label>
                        <ActionError value=act.value() />
                        <div class="actions">
                            <button class="btn btn--primary" type="button" on:click=move |_| send(true)><Icon name="check" class="icon--16" />{t(l, "review.accept")}</button>
                            <button class="btn btn--secondary" type="button" on:click=move |_| send(false)><Icon name="rotate-ccw" class="icon--16" />{t(l, "review.revise")}</button>
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        {match latest_review {
                            Some(rv) => view! { <ReviewCard r=rv /> }.into_any(),
                            None => view! { <Empty icon="circle-check-big" title=t(l, "review.already") /> }.into_any(),
                        }}
                    }
                        .into_any()
                }}
            </section>
        </div>
    }
}
