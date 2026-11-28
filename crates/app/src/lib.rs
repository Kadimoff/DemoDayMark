// F2 DemoDay (branch f2-demoday): the live panel views nest deeper than the default limit
#![recursion_limit = "256"]
//! munsif.im app crate: Leptos components, shared types, server functions.

pub mod api;
// F2 DemoDay (branch f2-demoday)
pub mod demoday;
pub mod i18n;
pub mod icons;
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
    path, SsrMode,
};

/// Version string used to bust caches of static CSS.
pub const ASSET_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Language, theme and page kind for the `<html>` element (server only; the
/// client reads the language back from the DOM so hydration matches).
/// Theme is `None` for visitors without a choice (system preference applies).
#[cfg(feature = "ssr")]
pub fn shell_prefs() -> (String, Option<String>, bool) {
    let path = use_context::<http::request::Parts>()
        .map(|p| p.uri.path().to_string())
        .unwrap_or_default();
    let landing = is_landing_path(&path);
    if let Some(a) = ssr::auth_opt() {
        let lang = if path == "/en" {
            "en".to_string()
        } else {
            a.lang
        };
        return (lang, Some(a.theme), landing);
    }
    let lang = if path == "/en" {
        "en".to_string()
    } else {
        ssr::request_cookie("lang")
            .filter(|l| l == "en")
            .unwrap_or_else(|| "az".into())
    };
    let theme = ssr::request_cookie("theme").filter(|t| t == "dark" || t == "light");
    (lang, theme, landing)
}

#[cfg(not(feature = "ssr"))]
pub fn shell_prefs() -> (String, Option<String>, bool) {
    ("az".into(), None, false)
}

/// The public landing pages use the design system stylesheets; app pages use app.css.
pub fn is_landing_path(path: &str) -> bool {
    path == "/" || path == "/en" || path == "/en/"
}

/// Theme script from the design prototypes, run before first paint (key `ij.theme`).
const THEME_JS: &str = r#"try{var t=localStorage.getItem("ij.theme");if(t==="light"||t==="dark")document.documentElement.dataset.theme=t}catch(e){}"#;

pub fn shell(options: LeptosOptions) -> impl IntoView {
    let (lang, theme, landing) = shell_prefs();
    let v = ASSET_VERSION;
    let styles: Vec<String> = if landing {
        vec![
            format!("/style/tokens.css?v={v}"),
            format!("/style/components.css?v={v}"),
            format!("/style/landing.css?v={v}"),
        ]
    } else {
        vec![
            format!("/style/tokens.css?v={v}"),
            format!("/style/components.css?v={v}"),
            format!("/style/app.css?v={v}"),
            format!("/style/munsif.css?v={v}"),
        ]
    };
    view! {
        <!DOCTYPE html>
        <html lang=lang data-theme=theme>
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
                <meta name="color-scheme" content="light dark" />
                {landing.then(|| view! { <script inner_html=THEME_JS></script> })}
                <link rel="icon" href="/brand/munsif-favicon.svg" type="image/svg+xml" />
                {styles.into_iter().map(|href| view! { <link rel="stylesheet" href=href /> }).collect_view()}
                {landing.then(|| view! { <script src=format!("/design/site.js?v={v}") defer></script> })}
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
                <Route path=path!("/request") view=auth::RequestView />
                <Route path=path!("/o/:slug/p/:id/reytinq") view=public::PublicRankingView ssr=SsrMode::Async />
                <Route path=path!("/notifications") view=profile::NotificationsView />
                <Route path=path!("/menu") view=MenuView />
                <Route path=path!("/home") view=learn::HomeView />
                <Route path=path!("/map") view=learn::MapView />
                <Route path=path!("/modules/:id") view=learn::ModuleView />
                <Route path=path!("/ranking") view=learn::RankingView />
                <Route path=path!("/tasks") view=tasks::TasksView />
                <Route path=path!("/tasks/:id") view=tasks::TaskView />
                <Route path=path!("/profile") view=profile::ProfileView />
                <Route path=path!("/u/:id") view=profile::ProfileView />
                <Route path=path!("/settings") view=profile::SettingsView />
                <Route path=path!("/my-team") view=profile::TeamView />
                <Route path=path!("/teams/:id") view=profile::TeamView />
                <Route path=path!("/review") view=review::QueueView />
                <Route path=path!("/review/:id") view=review::ReviewView />
                <Route path=path!("/panel") view=admin::DashboardView />
                <Route path=path!("/panel/programs") view=admin::ProgramsView />
                <Route path=path!("/panel/map") view=admin::MapEditorView />
                <Route path=path!("/panel/tasks") view=admin::TasksAdminView />
                <Route path=path!("/panel/people") view=admin::PeopleView />
                <Route path=path!("/root") view=admin::RootView />
                // F2 DemoDay (branch f2-demoday)
                <Route path=path!("/demoday") view=demoday::ui::SetupView />
                <Route path=path!("/demoday/live") view=demoday::ui::LiveView />
                <Route path=path!("/demoday/pult") view=demoday::ui::PultView />
                <Route path=path!("/demoday/qr") view=demoday::ui::QrView />
                <Route path=path!("/demoday/history") view=demoday::ui::HistoryView />
                <Route path=path!("/j/:code") view=demoday::ui::JoinView />
                <Route path=path!("/jp/:code") view=demoday::ui::PickView />
                <Route path=path!("/juror") view=demoday::ui::JurorView />
                <Route path=path!("/t") view=demoday::ui::TeamLoginView />
                <Route path=path!("/t/:code") view=demoday::ui::TeamLoginView />
                <Route path=path!("/komanda") view=demoday::ui::TeamView />
                <Route path=path!("/o/:slug/stage") view=demoday::ui::StageView />
                <Route path=path!("/o/:slug/timer") view=demoday::ui::TimerScreen />
                <Route path=path!("/o/:slug/speaker") view=demoday::ui::SpeakerView />
                <Route path=path!("/o/:slug/reveal") view=demoday::ui::RevealView />
            </Routes>
        </Router>
    }
}
