//! Public landing page (neutral placeholder until the design prototype is ported).

use super::{use_lang, AppFrame};
use crate::i18n::{t, Lang};
use leptos::prelude::*;
use leptos_meta::Title;

#[component]
pub fn LandingView() -> impl IntoView {
    landing(use_lang())
}

#[component]
pub fn LandingEnView() -> impl IntoView {
    provide_context(Lang::En);
    landing(Lang::En)
}

fn landing(l: Lang) -> impl IntoView {
    let pillars = [
        ("land.p1_title", "land.p1_text", "/map"),
        ("land.p2_title", "land.p2_text", "/tasks"),
        ("land.p3_title", "land.p3_text", "/ranking"),
    ];
    let roles = [
        ("role.participant", "land.r_participant"),
        ("role.mentor", "land.r_mentor"),
        ("role.coordinator", "land.r_coordinator"),
    ];
    view! {
        <Title text=t(l, "land.meta_title") />
        <AppFrame>
            <section class="hero">
                <h1>{t(l, "land.h1")}</h1>
                <p class="lead">{t(l, "land.lead")}</p>
                <p class="btnrow">
                    <a class="btn btn-primary" href="/login">{t(l, "land.cta_login")}</a>
                    <a class="btn" href="#how">{t(l, "land.cta_how")}</a>
                </p>
                <p class="muted small">
                    {match l {
                        Lang::Az => view! { <a href="/en" hreflang="en">"English"</a> }.into_any(),
                        Lang::En => view! { <a href="/" hreflang="az">"Azərbaycanca"</a> }.into_any(),
                    }}
                </p>
            </section>
            <section id="how" class="pillars">
                {pillars
                    .into_iter()
                    .map(|(h, p, _)| view! {
                        <article class="card pillar">
                            <h2>{t(l, h)}</h2>
                            <p>{t(l, p)}</p>
                        </article>
                    })
                    .collect_view()}
            </section>
            <section class="card">
                <h2>{t(l, "land.roles")}</h2>
                <dl class="facts roles">
                    {roles
                        .into_iter()
                        .map(|(r, d)| view! {
                            <dt>{t(l, r)}</dt>
                            <dd>{t(l, d)}</dd>
                        })
                        .collect_view()}
                </dl>
            </section>
            <section class="card cta">
                <h2>{t(l, "land.final")}</h2>
                <p><a class="btn btn-primary" href="/login">{t(l, "land.cta_login")}</a></p>
            </section>
        </AppFrame>
    }
}
