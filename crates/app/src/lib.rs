//! munsif.im app crate: Leptos components, shared types, server functions.

pub mod api;
pub mod i18n;
pub mod svg;
pub mod types;
pub mod ui;

#[cfg(feature = "ssr")]
pub mod ssr;

use i18n::Lang;
use leptos::prelude::*;
use leptos_meta::*;
use leptos_router::{
    components::{Route, Router, Routes},
    path,
};

/// Version string used to bust caches of static CSS.
pub const ASSET_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Language and theme for the `<html>` element (server only; the client reads
/// them back from the DOM so hydration matches).
#[cfg(feature = "ssr")]
pub fn shell_prefs() -> (String, String) {
    if let Some(a) = ssr::auth_opt() {
        return (a.lang, a.theme);
    }
    let lang = ssr::request_cookie("lang")
        .filter(|l| l == "en")
        .unwrap_or_else(|| "az".into());
    let theme = ssr::request_cookie("theme")
        .filter(|t| t == "dark")
        .unwrap_or_else(|| "light".into());
    (lang, theme)
}

#[cfg(not(feature = "ssr"))]
pub fn shell_prefs() -> (String, String) {
    ("az".into(), "light".into())
}

pub fn shell(options: LeptosOptions) -> impl IntoView {
    let (lang, theme) = shell_prefs();
    let css1 = format!("/style/tokens.css?v={ASSET_VERSION}");
    let css2 = format!("/style/app.css?v={ASSET_VERSION}");
    view! {
        <!DOCTYPE html>
        <html lang=lang data-theme=theme>
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <meta name="color-scheme" content="light dark" />
                <link rel="icon" href="/brand/munsif-favicon.svg" type="image/svg+xml" />
                <link rel="stylesheet" href=css1 />
                <link rel="stylesheet" href=css2 />
                <AutoReload options=options.clone() />
                <HydrationScripts options />
                <MetaTags />
            </head>
            <body>
                <App />
            </body>
        </html>
    }
}

/// Initial UI language: from the request on the server, from `<html lang>` in the browser.
fn initial_lang() -> Lang {
    #[cfg(feature = "ssr")]
    {
        Lang::from_code(&shell_prefs().0)
    }
    #[cfg(not(feature = "ssr"))]
    {
        let code = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
            .and_then(|e| e.get_attribute("lang"))
            .unwrap_or_default();
        Lang::from_code(&code)
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    provide_context(initial_lang());
    let me = Resource::new(|| (), |_| api::get_me());
    provide_context(ui::MeRes(me));
    use ui::*;
    view! {
        <Title text="munsif.im" />
        <Router>
            <Routes fallback=|| view! { <NotFoundView /> }>
                <Route path=path!("/") view=landing::LandingView />
                <Route path=path!("/en") view=landing::LandingEnView />
                <Route path=path!("/login") view=auth::LoginView />
                <Route path=path!("/join/:code") view=auth::JoinView />
                <Route path=path!("/home") view=learn::HomeView />
                <Route path=path!("/map") view=learn::MapView />
                <Route path=path!("/modules/:id") view=learn::ModuleView />
                <Route path=path!("/ranking") view=learn::RankingView />
                <Route path=path!("/tasks") view=tasks::TasksView />
                <Route path=path!("/tasks/:id") view=tasks::TaskView />
                <Route path=path!("/profile") view=profile::ProfileView />
                <Route path=path!("/u/:id") view=profile::ProfileView />
                <Route path=path!("/settings") view=profile::SettingsView />
                <Route path=path!("/team") view=profile::TeamView />
                <Route path=path!("/teams/:id") view=profile::TeamView />
                <Route path=path!("/review") view=review::QueueView />
                <Route path=path!("/review/:id") view=review::ReviewView />
                <Route path=path!("/admin") view=admin::DashboardView />
                <Route path=path!("/admin/programs") view=admin::ProgramsView />
                <Route path=path!("/admin/map") view=admin::MapEditorView />
                <Route path=path!("/admin/tasks") view=admin::TasksAdminView />
                <Route path=path!("/admin/people") view=admin::PeopleView />
                <Route path=path!("/root") view=admin::RootView />
            </Routes>
        </Router>
    }
}
