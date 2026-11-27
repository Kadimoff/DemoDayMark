//! UI components and pages.

pub mod admin;
pub mod auth;
pub mod landing;
pub mod learn;
pub mod profile;
pub mod review;
pub mod tasks;

use crate::i18n::{t, Lang};
use crate::types::Me;
use leptos::prelude::*;
use leptos_router::components::A;

/// The current user, loaded once per page load.
#[derive(Clone, Copy)]
pub struct MeRes(pub Resource<Result<Option<Me>, ServerFnError>>);

pub fn use_lang() -> Lang {
    use_context::<Lang>().unwrap_or_default()
}

/// Translate a server error (its message is an i18n key).
pub fn err_text(l: Lang, e: &ServerFnError) -> String {
    let key = match e {
        ServerFnError::ServerError(s) => s.as_str(),
        _ => "err.network",
    };
    let v = t(l, key);
    if v == "?" {
        t(l, "err.internal").to_string()
    } else {
        v.to_string()
    }
}

pub fn pct(v: f64) -> String {
    format!("{:.0}%", (v * 100.0).clamp(0.0, 100.0))
}

pub fn num1(v: f64) -> String {
    format!("{v:.1}")
}

#[component]
pub fn ErrorBox(e: ServerFnError) -> impl IntoView {
    let l = use_lang();
    let unauth = matches!(&e, ServerFnError::ServerError(s) if s == "err.unauthorized");
    view! {
        <div class="notice notice-error" role="alert">
            <p>{err_text(l, &e)}</p>
            {unauth.then(|| view! { <p><a href="/login">{t(l, "nav.login")}</a></p> })}
        </div>
    }
}

/// Error line for an action result (renders nothing on success / idle).
#[component]
pub fn ActionError<O, V>(value: V) -> impl IntoView
where
    O: Clone + Send + Sync + 'static,
    V: With<Value = Option<Result<O, ServerFnError>>> + Send + Sync + 'static,
{
    let l = use_lang();
    move || {
        value.with(|v| match v {
            Some(Err(e)) => Some(view! { <p class="form-error" role="alert">{err_text(l, e)}</p> }),
            _ => None,
        })
    }
}

#[component]
pub fn Loading() -> impl IntoView {
    let l = use_lang();
    view! { <p class="muted loading">{t(l, "common.loading")}</p> }
}

#[component]
pub fn StatusBadge(#[prop(into)] status: String) -> impl IntoView {
    let l = use_lang();
    let key = format!("st.{status}");
    view! { <span class=format!("badge st-{status}")>{t(l, &key)}</span> }
}

#[component]
pub fn Bar(value: f64, #[prop(optional, into)] label: String) -> impl IntoView {
    let w = format!("width:{:.1}%", (value * 100.0).clamp(0.0, 100.0));
    view! {
        <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=format!("{:.0}", value * 100.0) aria-label=label>
            <span style=w></span>
        </div>
    }
}

#[component]
pub fn NotFoundView() -> impl IntoView {
    let l = use_lang();
    #[cfg(feature = "ssr")]
    if let Some(r) = use_context::<leptos_axum::ResponseOptions>() {
        r.set_status(http::StatusCode::NOT_FOUND);
    }
    view! {
        <AppFrame>
            <section class="card narrow">
                <h1>{t(l, "nf.title")}</h1>
                <p class="muted">{t(l, "nf.text")}</p>
                <p><a class="btn" href="/">{t(l, "nf.back")}</a></p>
            </section>
        </AppFrame>
    }
}

fn nav_items(me: &Me) -> Vec<(&'static str, &'static str)> {
    match me.role.as_str() {
        "root" => vec![("/root", "nav.root")],
        "coordinator" => vec![
            ("/admin", "nav.dashboard"),
            ("/admin/map", "nav.map_editor"),
            ("/admin/tasks", "nav.tasks"),
            ("/admin/people", "nav.people"),
            ("/review", "nav.review"),
            ("/ranking", "nav.ranking"),
            ("/admin/programs", "nav.programs"),
            // F2 DemoDay (branch f2-demoday)
            ("/demoday", "nav.demoday"),
        ],
        "mentor" => vec![
            ("/review", "nav.review"),
            ("/map", "nav.map"),
            ("/ranking", "nav.ranking"),
            ("/profile", "nav.profile"),
        ],
        _ => vec![
            ("/home", "nav.home"),
            ("/map", "nav.map"),
            ("/tasks", "nav.tasks"),
            ("/team", "nav.team"),
            ("/ranking", "nav.ranking"),
            ("/profile", "nav.profile"),
        ],
    }
}

#[component]
pub fn Brand() -> impl IntoView {
    view! {
        <a class="brand" href="/" rel="external" aria-label="munsif.im">
            <img class="brand-mark" src="/brand/munsif-mark.svg" alt="" width="28" height="28" />
            <span class="brand-word">"munsif.im"</span>
        </a>
    }
}

/// Page frame: top bar with brand, role navigation, programme name and account links.
#[component]
pub fn AppFrame(children: Children) -> impl IntoView {
    let l = use_lang();
    let me = expect_context::<MeRes>().0;
    view! {
        <a class="skip" href="#main">{t(l, "common.skip")}</a>
        <header class="topbar">
            <div class="topbar-in">
                <Brand />
                <Suspense fallback=|| ()>
                    {move || Suspend::new(async move {
                        match me.await {
                            Ok(Some(m)) => {
                                let items = nav_items(&m);
                                let prog = m.program_name.clone();
                                let archived = m.program_archived;
                                view! {
                                    <nav class="mainnav" aria-label=t(l, "nav.main")>
                                        {items
                                            .into_iter()
                                            .map(|(href, key)| view! { <A href=href>{t(l, key)}</A> })
                                            .collect_view()}
                                    </nav>
                                    <div class="account">
                                        {(!prog.is_empty())
                                            .then(|| {
                                                view! {
                                                    <span class="prog" title=t(l, "common.program")>
                                                        {prog}
                                                        {archived.then(|| view! { <span class="badge">{t(l, "prog.archived")}</span> })}
                                                    </span>
                                                }
                                            })}
                                        <A href="/settings" attr:class="acc-link">{t(l, "nav.settings")}</A>
                                        <form method="post" action="/logout" class="inline">
                                            <button type="submit" class="linkish">{t(l, "nav.logout")}</button>
                                        </form>
                                    </div>
                                }
                                    .into_any()
                            }
                            _ => {
                                view! {
                                    <div class="account">
                                        <a href="/login" class="btn btn-small">{t(l, "nav.login")}</a>
                                    </div>
                                }
                                    .into_any()
                            }
                        }
                    })}
                </Suspense>
            </div>
        </header>
        <main id="main" class="wrap">{children()}</main>
        <footer class="foot wrap">
            <span>"munsif.im"</span>
            <span class="muted">{t(l, "foot.tagline")}</span>
        </footer>
    }
}

/// Reload the whole page (after login, language or theme change).
pub fn hard_go(path: &str) {
    #[cfg(feature = "hydrate")]
    if let Some(w) = web_sys::window() {
        let _ = w.location().assign(path);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = path;
}

/// Section header with optional right-side content.
#[component]
pub fn PageHead(
    #[prop(into)] title: String,
    #[prop(optional, into)] sub: String,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="pagehead">
            <div>
                <h1>{title}</h1>
                {(!sub.is_empty()).then(|| view! { <p class="muted">{sub}</p> })}
            </div>
            {children.map(|c| view! { <div class="pagehead-side">{c()}</div> })}
        </div>
    }
}
