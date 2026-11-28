//! Public leaderboard of a programme (only when the coordinator turned it on).
//! Display names, team names and score parts only.

use super::{num1, use_lang, Avatar, Empty, ErrorBox, Loading, PublicFrame};
use crate::api::get_public_ranking;
use crate::i18n::{t, tf, Lang};
use crate::types::PublicRow;
use leptos::prelude::*;
use leptos_meta::{Meta, Title};
use leptos_router::hooks::use_params_map;

#[component]
pub fn PublicRankingView() -> impl IntoView {
    let l = use_lang();
    let params = use_params_map();
    let key = move || {
        let p = params.read();
        (
            p.get("slug").unwrap_or_default(),
            p.get("id").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0),
        )
    };
    let data = Resource::new(key, |(slug, id)| get_public_ranking(slug, id));
    let teams_tab = RwSignal::new(false);
    view! {
        <Meta name="robots" content="noindex" />
        <PublicFrame wide=true>
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => {
                            #[cfg(feature = "ssr")]
                            if let Some(r) = use_context::<leptos_axum::ResponseOptions>() {
                                r.set_status(http::StatusCode::NOT_FOUND);
                            }
                            view! { <div class="auth"><section class="card auth-card"><ErrorBox e /></section></div> }.into_any()
                        }
                        Ok(r) => {
                            let w = r.weights;
                            let formula = format!(
                                "{} = {:.0}% XP + {:.0}% {} + {:.0}% {}{}",
                                t(l, "rank.score"),
                                w.module_xp * 100.0,
                                w.task_quality * 100.0,
                                t(l, "rank.c_quality_short"),
                                w.on_time * 100.0,
                                t(l, "rank.c_on_time_short"),
                                if w.demoday > 0.0 { format!(" + {:.0}% DemoDay", w.demoday * 100.0) } else { String::new() }
                            );
                            view! {
                                <Title text=format!("{} | munsif.im", r.program_name) />
                                <div class="page-head">
                                    <div class="page-head__text">
                                        <p class="meta">{r.org_name.clone()}</p>
                                        <h1 class="page-title">{r.program_name.clone()}</h1>
                                        <p class="page-sub">{tf(l, "pub.sub", &[&r.people.len().to_string(), &r.teams.len().to_string()])}</p>
                                    </div>
                                    <div class="seg" role="tablist" aria-label=t(l, "rank.kind")>
                                        <button class="seg__btn" role="tab" type="button" aria-selected=move || (!teams_tab.get()).to_string() on:click=move |_| teams_tab.set(false)>{t(l, "rank.people")}</button>
                                        <button class="seg__btn" role="tab" type="button" aria-selected=move || teams_tab.get().to_string() on:click=move |_| teams_tab.set(true)>{t(l, "rank.teams")}</button>
                                    </div>
                                </div>
                                <div class="cols cols--wide">
                                    <div class="min0">
                                        <div hidden=move || teams_tab.get()>{public_table(l, r.people.clone(), false)}</div>
                                        <div hidden=move || !teams_tab.get()>{public_table(l, r.teams.clone(), true)}</div>
                                    </div>
                                    <section class="card formula">
                                        <h2 class="card__title t-1">{t(l, "profile.breakdown")}</h2>
                                        <p><code>{formula}</code></p>
                                        <p>{t(l, "rank.formula_1")}</p>
                                        <p>{t(l, "pub.note")}</p>
                                    </section>
                                </div>
                            }
                                .into_any()
                        }
                    }
                })}
            </Suspense>
        </PublicFrame>
    }
}

fn public_table(l: Lang, rows: Vec<PublicRow>, team: bool) -> impl IntoView {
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
                        {rows.into_iter().map(|r| view! {
                            <tr>
                                <td class="num col-place">{r.place}</td>
                                <td>
                                    <span class="who">
                                        <Avatar name=r.name.clone() team=team />
                                        <span class="min0">
                                            <span class="who__name">{r.name.clone()}</span>
                                            {r.team.clone().map(|tm| view! { <br /><span class="who__sub">{tm}</span> })}
                                            <span class="score-bar" aria-hidden="true">
                                                <span class="score-bar__part" style=format!("--w:{:.2}", r.xp_pts.max(0.01))></span>
                                                <span class="score-bar__part score-bar__part--2" style=format!("--w:{:.2}", r.quality_pts.max(0.01))></span>
                                                <span class="score-bar__part score-bar__part--3" style=format!("--w:{:.2}", r.on_time_pts.max(0.01))></span>
                                                <span class="score-bar__part score-bar__part--empty" style=format!("--w:{:.2}", (100.0 - r.score).max(0.01))></span>
                                            </span>
                                        </span>
                                    </span>
                                </td>
                                <td class="num col-wide">{num1(r.xp_pts)}</td>
                                <td class="num col-wide">{num1(r.quality_pts)}</td>
                                <td class="num col-wide">{num1(r.on_time_pts)}</td>
                                <td class="num t-1 t-strong">{num1(r.score)}</td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
        </div>
    }
    .into_any()
}
