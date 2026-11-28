//! UI components and pages. Markup follows the munsif.im design system
//! (style/components.css + style/app.css, class names unchanged); app-only
//! additions live in style/munsif.css.

pub mod admin;
pub mod auth;
pub mod editor;
pub mod landing;
pub mod learn;
pub mod people;
pub mod profile;
pub mod public;
pub mod review;
pub mod root;
pub mod tasks;
pub mod tasks_admin;

use crate::api::SetPrefs;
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

/// Initials for avatars ("Aysel Məmmədova" -> "AM").
pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect()
}

/// Short date and time in Baku time from a unix timestamp: "1 dekabr, 18:00".
pub fn human_dt(l: Lang, ts: i64) -> String {
    let local = ts + 4 * 3600;
    let days = local.div_euclid(86400);
    let secs = local.rem_euclid(86400);
    // civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let key = format!("month.{m}");
    format!(
        "{d} {}, {:02}:{:02}",
        t(l, &key),
        secs / 3600,
        (secs % 3600) / 60
    )
}

/// Lucide icon (inner markup from `icons.rs`), one size and stroke.
#[component]
pub fn Icon(name: &'static str, #[prop(optional)] class: &'static str) -> impl IntoView {
    let cls = if class.is_empty() {
        "icon".to_string()
    } else {
        format!("icon {class}")
    };
    view! { <svg class=cls viewBox="0 0 24 24" aria-hidden="true" focusable="false" inner_html=crate::icons::inner(name)></svg> }
}

#[component]
pub fn Logo(#[prop(optional)] h: Option<u32>) -> impl IntoView {
    let h = h.unwrap_or(26);
    let w = h * 834 / 240;
    view! {
        <img class="brand-logo brand-logo--light" src="/brand/munsif-logo-light.svg" alt="munsif.im" width=w height=h />
        <img class="brand-logo brand-logo--dark" src="/brand/munsif-logo-dark-flat.svg" alt="munsif.im" width=w height=h />
    }
}

/// Status pill for task and module states.
pub fn status_class(status: &str) -> &'static str {
    match status {
        "assigned" | "open" => "status--assigned",
        "in_progress" => "status--progress",
        "submitted" => "status--submitted",
        "pending" => "status--review",
        "accepted" | "done" | "approved" => "status--accepted",
        "revise" => "status--rework",
        "overdue" => "status--late",
        "locked" | "blocked" => "status--locked",
        "ready" => "status--submitted",
        _ => "",
    }
}

#[component]
pub fn StatusBadge(#[prop(into)] status: String) -> impl IntoView {
    let l = use_lang();
    let key = format!("st.{status}");
    view! { <span class=format!("status {}", status_class(&status))>{t(l, &key)}</span> }
}

/// The signature ring (progress share 0..=1), built as SVG markup.
#[component]
pub fn Ring(
    p: f64,
    #[prop(optional)] size: Option<u32>,
    #[prop(optional)] stroke: Option<u32>,
    #[prop(optional)] no_label: bool,
    #[prop(optional)] time: bool,
    #[prop(optional, into)] title: String,
) -> impl IntoView {
    let svg = crate::svg::ring(
        (p * 100.0).round().clamp(0.0, 100.0) as i32,
        size.unwrap_or(40),
        stroke.unwrap_or(4),
        !no_label,
        time,
        &title,
    );
    view! { <span class="svgbox" inner_html=svg></span> }
}

#[component]
pub fn Avatar(
    #[prop(into)] name: String,
    #[prop(optional)] class: &'static str,
    #[prop(optional)] team: bool,
) -> impl IntoView {
    let text = if team {
        name.chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .flat_map(|c| c.to_uppercase())
            .collect()
    } else {
        initials(&name)
    };
    let cls = format!(
        "avatar{}{}",
        if team { " avatar--team" } else { "" },
        if class.is_empty() {
            String::new()
        } else {
            format!(" {class}")
        }
    );
    view! { <span class=cls aria-hidden="true">{text}</span> }
}

/// Deadline chip: amber when close.
#[component]
pub fn Due(#[prop(into)] text: String, #[prop(optional)] soon: bool) -> impl IntoView {
    view! {
        <span class=if soon { "due due--soon" } else { "due" }>
            <Icon name="calendar-clock" />
            {text}
        </span>
    }
}

#[component]
pub fn Empty(
    icon: &'static str,
    #[prop(into)] title: String,
    #[prop(optional, into)] text: String,
) -> impl IntoView {
    view! {
        <div class="empty">
            <span class="empty__icon"><Icon name=icon /></span>
            <p class="empty__title">{title}</p>
            {(!text.is_empty()).then(|| view! { <p class="empty__text">{text}</p> })}
        </div>
    }
}

#[component]
pub fn ErrorBox(e: ServerFnError) -> impl IntoView {
    let l = use_lang();
    let unauth = matches!(&e, ServerFnError::ServerError(s) if s == "err.unauthorized");
    view! {
        <div class="notice notice-error" role="alert">
            <Icon name="circle-alert" />
            <div>
                <p>{err_text(l, &e)}</p>
                {unauth.then(|| view! { <p><a class="btn btn--link" href="/login">{t(l, "nav.login")}</a></p> })}
            </div>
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
            Some(Err(e)) => {
                Some(view! { <p class="field__error form-error" role="alert">{err_text(l, e)}</p> })
            }
            _ => None,
        })
    }
}

/// Confirmation line for a finished action.
#[component]
pub fn ActionOk<O, V>(value: V, key: &'static str) -> impl IntoView
where
    O: Clone + Send + Sync + 'static,
    V: With<Value = Option<Result<O, ServerFnError>>> + Send + Sync + 'static,
{
    let l = use_lang();
    move || {
        value.with(|v| match v {
            Some(Ok(_)) => Some(view! { <p class="notice notice-ok" role="status"><Icon name="check" />{t(l, key)}</p> }),
            _ => None,
        })
    }
}

/// Delete button with an inline second step ("Delete? Yes / No").
#[component]
pub fn ConfirmDelete(
    #[prop(into)] on_confirm: Callback<()>,
    #[prop(optional)] label_key: Option<&'static str>,
    #[prop(optional, into)] what: String,
) -> impl IntoView {
    let l = use_lang();
    let asking = RwSignal::new(false);
    let label = t(l, label_key.unwrap_or("common.delete"));
    let aria = if what.is_empty() {
        label.to_string()
    } else {
        format!("{label}: {what}")
    };
    view! {
        <span class="confirm">
            {move || {
                if asking.get() {
                    view! {
                        <span class="confirm__ask" role="group">
                            <span class="confirm__q">{t(l, "common.sure")}</span>
                            <button type="button" class="btn btn--sm btn--danger" on:click=move |_| {
                                asking.set(false);
                                on_confirm.run(());
                            }>{t(l, "common.yes_delete")}</button>
                            <button type="button" class="btn btn--sm btn--ghost" on:click=move |_| asking.set(false)>{t(l, "common.cancel")}</button>
                        </span>
                    }
                        .into_any()
                } else {
                    let aria = aria.clone();
                    view! {
                        <button type="button" class="btn btn--sm btn--ghost btn--quiet-danger" aria-label=aria on:click=move |_| asking.set(true)>
                            <Icon name="trash-2" class="icon--16" />
                            <span>{label}</span>
                        </button>
                    }
                        .into_any()
                }
            }}
        </span>
    }
}

#[component]
pub fn Loading() -> impl IntoView {
    let l = use_lang();
    view! { <p class="meta loading">{t(l, "common.loading")}</p> }
}

#[component]
pub fn NotFoundView() -> impl IntoView {
    let l = use_lang();
    #[cfg(feature = "ssr")]
    if let Some(r) = use_context::<leptos_axum::ResponseOptions>() {
        r.set_status(http::StatusCode::NOT_FOUND);
    }
    view! {
        <PublicFrame>
            <section class="card auth-card">
                <Empty icon="map" title=t(l, "nf.title") text=t(l, "nf.text") />
                <p class="actions actions--center"><a class="btn btn--primary" href="/" rel="external">{t(l, "nf.back")}</a></p>
            </section>
        </PublicFrame>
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

struct NavItem {
    href: &'static str,
    key: &'static str,
    icon: &'static str,
    count: bool,
}

const fn ni(href: &'static str, key: &'static str, icon: &'static str) -> NavItem {
    NavItem {
        href,
        key,
        icon,
        count: false,
    }
}

const fn nc(href: &'static str, key: &'static str, icon: &'static str) -> NavItem {
    NavItem {
        href,
        key,
        icon,
        count: true,
    }
}

/// Sidebar groups: (group label key or "", items).
fn nav_groups(role: &str) -> Vec<(&'static str, Vec<NavItem>)> {
    match role {
        "root" => vec![("", vec![ni("/root", "nav.root", "building-2")])],
        "coordinator" => vec![
            (
                "",
                vec![
                    ni("/panel", "nav.dashboard", "layout-dashboard"),
                    ni("/panel/people", "nav.people", "users"),
                    ni("/panel/tasks", "nav.tasks", "list-checks"),
                    nc("/review", "nav.review", "inbox"),
                    ni("/ranking", "nav.ranking", "trophy"),
                ],
            ),
            (
                "nav.setup",
                vec![
                    ni("/panel/map", "nav.map_editor", "map"),
                    ni("/map", "nav.map", "layers"),
                    ni("/panel/programs", "nav.programs", "sliders-horizontal"),
                ],
            ),
            (
                "nav.demoday",
                vec![
                    ni("/demoday", "nav.dd_setup", "presentation"),
                    ni("/demoday/live", "nav.dd_live", "timer"),
                    ni("/demoday/qr", "nav.dd_qr", "qr-code"),
                ],
            ),
        ],
        "mentor" => vec![(
            "",
            vec![
                nc("/review", "nav.review", "inbox"),
                ni("/map", "nav.map", "map"),
                ni("/ranking", "nav.ranking", "trophy"),
                ni("/profile", "nav.profile", "user"),
            ],
        )],
        _ => vec![
            (
                "",
                vec![
                    ni("/home", "nav.home", "house"),
                    ni("/map", "nav.map", "map"),
                    nc("/tasks", "nav.tasks", "list-checks"),
                    ni("/ranking", "nav.ranking", "trophy"),
                ],
            ),
            (
                "nav.team_group",
                vec![
                    ni("/my-team", "nav.team", "users"),
                    ni("/profile", "nav.profile", "user"),
                ],
            ),
        ],
    }
}

/// Phone tab bar: at most five items.
fn tab_items(role: &str) -> Vec<NavItem> {
    match role {
        "root" => vec![
            ni("/root", "nav.root", "building-2"),
            ni("/notifications", "nav.notifications", "bell"),
            ni("/menu", "nav.more", "menu"),
        ],
        "coordinator" => vec![
            ni("/panel", "tab.dashboard", "layout-dashboard"),
            ni("/panel/people", "tab.people", "users"),
            ni("/panel/tasks", "nav.tasks", "list-checks"),
            ni("/ranking", "nav.ranking", "trophy"),
            ni("/menu", "nav.more", "menu"),
        ],
        "mentor" => vec![
            ni("/review", "tab.queue", "inbox"),
            ni("/map", "tab.map", "map"),
            ni("/ranking", "nav.ranking", "trophy"),
            ni("/profile", "nav.profile", "user"),
            ni("/menu", "nav.more", "menu"),
        ],
        _ => vec![
            ni("/home", "nav.home", "house"),
            ni("/map", "tab.map", "map"),
            ni("/tasks", "nav.tasks", "list-checks"),
            ni("/ranking", "nav.ranking", "trophy"),
            ni("/profile", "nav.profile", "user"),
        ],
    }
}

fn role_line(l: Lang, m: &Me) -> String {
    let role = t(l, &format!("role.{}", m.role)).to_string();
    if m.team_name.is_empty() {
        role
    } else {
        format!("{role}, {}", m.team_name)
    }
}

/// Week of the programme, e.g. "11 / 14 həftə".
fn week_line(l: Lang, m: &Me) -> String {
    if m.program_name.is_empty() {
        return m.org_name.clone();
    }
    if m.program_archived {
        return t(l, "prog.archived_long").to_string();
    }
    m.org_name.clone()
}

#[component]
fn ThemeToggle(lang: String) -> impl IntoView {
    let l = use_lang();
    let act = ServerAction::<SetPrefs>::new();
    let label = t(l, "common.theme");
    view! {
        <button class="btn btn--icon" type="button" aria-label=label title=label on:click=move |_| {
            #[cfg(feature = "hydrate")]
            {
                let root = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element());
                if let Some(root) = root {
                    let cur = root.get_attribute("data-theme").unwrap_or_default();
                    let dark_now = if cur.is_empty() {
                        web_sys::window()
                            .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
                            .map(|m| m.matches())
                            .unwrap_or(false)
                    } else {
                        cur == "dark"
                    };
                    let next = if dark_now { "light" } else { "dark" };
                    let _ = root.set_attribute("data-theme", next);
                    act.dispatch(SetPrefs { lang: lang.clone(), theme: next.to_string() });
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = (&lang, act);
        }>
            <span class="theme-ico theme-ico--sun"><Icon name="sun" /></span>
            <span class="theme-ico theme-ico--moon"><Icon name="moon" /></span>
        </button>
    }
}

#[component]
fn Bell(unread: i64) -> impl IntoView {
    let l = use_lang();
    let label = if unread > 0 {
        format!("{}: {unread}", t(l, "nav.notifications"))
    } else {
        t(l, "nav.notifications").to_string()
    };
    view! {
        <A href="/notifications" attr:class="btn btn--icon bell" attr:aria-label=label.clone() attr:title=label>
            <Icon name="bell" />
            {(unread > 0).then(|| view! { <span class="bell__count">{if unread > 9 { "9+".to_string() } else { unread.to_string() }}</span> })}
        </A>
    }
}

/// App shell: sidebar (desktop), topbar, phone tab bar. For signed-in pages.
#[component]
pub fn AppFrame(children: Children) -> impl IntoView {
    let l = use_lang();
    let me = expect_context::<MeRes>().0;
    view! {
        <a class="skip" href="#main">{t(l, "common.skip")}</a>
        <div class="shell">
            <aside class="sidebar" aria-label=t(l, "nav.sections")>
                <div class="sidebar__in">
                    <a class="sidebar__brand" href="/" rel="external" aria-label="munsif.im"><Logo /></a>
                    <Suspense fallback=|| ()>
                        {move || Suspend::new(async move {
                            match me.await {
                                Ok(Some(m)) => sidebar_body(l, m).into_any(),
                                _ => ().into_any(),
                            }
                        })}
                    </Suspense>
                </div>
            </aside>
            <div class="shell__main">
                <header class="topbar">
                    <a class="topbar__brand" href="/" rel="external" aria-label="munsif.im">
                        <img class="brand-mark" src="/brand/munsif-mark-flat.svg" alt="" width="28" height="28" />
                    </a>
                    <Suspense fallback=|| ()>
                        {move || Suspend::new(async move {
                            match me.await {
                                Ok(Some(m)) => {
                                    let week = week_line(l, &m);
                                    let prog = if m.program_name.is_empty() { m.org_name.clone() } else { m.program_name.clone() };
                                    view! {
                                        <div class="topbar__context">
                                            <span class="topbar__program">{prog.clone()}</span>
                                            <span class="topbar__week">{week.clone()}</span>
                                        </div>
                                        <div class="topbar__desk">
                                            <span class="topbar__deskprog">{prog}</span>
                                            {m.program_archived.then(|| view! { <span class="badge">{t(l, "prog.archived")}</span> })}
                                        </div>
                                        <div class="topbar__end">
                                            <ThemeToggle lang=m.lang.clone() />
                                            <Bell unread=m.unread />
                                        </div>
                                    }
                                        .into_any()
                                }
                                _ => view! {
                                    <div class="topbar__end"><a class="btn btn--secondary btn--sm" href="/login">{t(l, "nav.login")}</a></div>
                                }
                                    .into_any(),
                            }
                        })}
                    </Suspense>
                </header>
                <main class="page" id="main">{children()}</main>
            </div>
        </div>
        <Suspense fallback=|| ()>
            {move || Suspend::new(async move {
                match me.await {
                    Ok(Some(m)) => tabbar(l, &m.role).into_any(),
                    _ => ().into_any(),
                }
            })}
        </Suspense>
    }
}

fn sidebar_body(l: Lang, m: Me) -> impl IntoView {
    let groups = nav_groups(&m.role);
    let count = m.nav_count;
    let coordinator = m.role == "coordinator";
    let prog = if m.program_name.is_empty() {
        t(l, "common.no_program").to_string()
    } else {
        m.program_name.clone()
    };
    let switch_inner = view! {
        <Avatar name=prog.clone() team=true />
        <span class="program-switch__text">
            <span class="program-switch__name">{prog.clone()}</span>
            <span class="program-switch__org">{m.org_name.clone()}</span>
        </span>
    };
    view! {
        {if coordinator {
            view! {
                <A href="/panel/programs" attr:class="program-switch" attr:aria-label=t(l, "nav.switch_program")>
                    {switch_inner}
                    <Icon name="chevron-down" class="icon--16" />
                </A>
            }
                .into_any()
        } else {
            view! { <div class="program-switch program-switch--static">{switch_inner}</div> }.into_any()
        }}
        <nav aria-label=t(l, "nav.main")>
            {groups
                .into_iter()
                .map(|(label, items)| {
                    view! {
                        {(!label.is_empty()).then(|| view! { <p class="nav__label">{t(l, label)}</p> })}
                        <div class="nav">
                            {items
                                .into_iter()
                                .map(|it| {
                                    let exact = it.href == "/panel" || it.href == "/demoday";
                                    view! {
                                        <A href=it.href exact=exact attr:class="nav__item">
                                            <Icon name=it.icon />
                                            <span>{t(l, it.key)}</span>
                                            {(it.count && count > 0).then(|| view! { <span class="nav__count">{count}</span> })}
                                        </A>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                })
                .collect_view()}
        </nav>
        <div class="sidebar__foot">
            <A href="/settings" attr:class="user-chip">
                <Avatar name=m.full_name.clone() class=if m.role == "participant" { "avatar--you" } else { "" } />
                <span class="user-chip__text">
                    <span class="user-chip__name">{m.full_name.clone()}</span>
                    <span class="user-chip__role">{role_line(l, &m)}</span>
                </span>
            </A>
            <form method="post" action="/logout" class="logout">
                <button type="submit" class="btn btn--ghost btn--sm btn--block logout__btn">
                    <Icon name="log-out" class="icon--16" />
                    {t(l, "nav.logout")}
                </button>
            </form>
        </div>
    }
}

fn tabbar(l: Lang, role: &str) -> impl IntoView {
    let items = tab_items(role);
    let n = items.len();
    view! {
        <nav class=format!("tabbar tabbar--{n}") aria-label=t(l, "nav.sections")>
            {items
                .into_iter()
                .map(|it| {
                    let exact = it.href == "/panel" || it.href == "/demoday";
                    view! {
                        <A href=it.href exact=exact attr:class="tabbar__item">
                            <Icon name=it.icon />
                            <span>{t(l, it.key)}</span>
                        </A>
                    }
                })
                .collect_view()}
        </nav>
    }
}

/// Frame for pages without a session: login, invite, request form, public board.
#[component]
pub fn PublicFrame(children: Children, #[prop(optional)] wide: bool) -> impl IntoView {
    let l = use_lang();
    let other = match l {
        Lang::Az => ("/en", "EN", "English"),
        Lang::En => ("/", "AZ", "Azərbaycanca"),
    };
    view! {
        <a class="skip" href="#main">{t(l, "common.skip")}</a>
        <header class="topbar topbar--public">
            <a class="public-brand" href="/" rel="external" aria-label="munsif.im"><Logo h=28 /></a>
            <div class="topbar__end">
                <a class="btn btn--ghost btn--sm" href=other.0 rel="external" hreflang=other.1.to_lowercase() title=other.2>{other.1}</a>
                <a class="btn btn--secondary btn--sm" href="/login" rel="external">{t(l, "nav.login")}</a>
            </div>
        </header>
        <main class=if wide { "page page--public page--wide" } else { "page page--public" } id="main">{children()}</main>
    }
}

/// Page header: title, optional subline and actions on the right.
#[component]
pub fn PageHead(
    #[prop(into)] title: String,
    #[prop(optional, into)] sub: String,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="page-head">
            <div class="page-head__text">
                <h1 class="page-title">{title}</h1>
                {(!sub.is_empty()).then(|| view! { <p class="page-sub">{sub}</p> })}
            </div>
            {children.map(|c| view! { <div class="page-actions">{c()}</div> })}
        </div>
    }
}

/// Breadcrumbs: (href, label) pairs, the last one is the current page.
#[component]
pub fn Crumbs(items: Vec<(String, String)>) -> impl IntoView {
    let l = use_lang();
    let n = items.len();
    view! {
        <nav class="crumbs" aria-label=t(l, "common.crumbs")>
            {items
                .into_iter()
                .enumerate()
                .map(|(i, (href, label))| {
                    if i + 1 < n {
                        view! { <a href=href>{label}</a><Icon name="chevron-right" /> }.into_any()
                    } else {
                        view! { <span>{label}</span> }.into_any()
                    }
                })
                .collect_view()}
        </nav>
    }
}

/// Phone "more" page: every section of the role plus settings and log out.
#[component]
pub fn MenuView() -> impl IntoView {
    let l = use_lang();
    let me = expect_context::<MeRes>().0;
    view! {
        <AppFrame>
            <PageHead title=t(l, "nav.more") />
            <Suspense fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    let m = me.await.ok().flatten().unwrap_or_default();
                    let groups = nav_groups(&m.role);
                    view! {
                        <section class="card card--flush">
                            <div class="list list--menu">
                                {groups
                                    .into_iter()
                                    .flat_map(|(_, items)| items)
                                    .chain([ni("/notifications", "nav.notifications", "bell"), ni("/settings", "nav.settings", "settings")])
                                    .map(|it| view! {
                                        <A href=it.href attr:class="list__row menu-row">
                                            <Icon name=it.icon />
                                            <span class="list__main"><span class="list__title">{t(l, it.key)}</span></span>
                                            <Icon name="chevron-right" class="icon--16" />
                                        </A>
                                    })
                                    .collect_view()}
                            </div>
                        </section>
                        <form method="post" action="/logout" class="menu-logout">
                            <button type="submit" class="btn btn--secondary btn--block"><Icon name="log-out" class="icon--16" />{t(l, "nav.logout")}</button>
                        </form>
                    }
                })}
            </Suspense>
        </AppFrame>
    }
}
