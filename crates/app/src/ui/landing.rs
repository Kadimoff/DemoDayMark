//! Public landing page (AZ at `/`, EN at `/en`). Markup and class names follow
//! the design prototype (munsifim-design landing.mjs); all copy comes from
//! `i18n` (`land.*`). Previews are drawn with the same SVG helpers as the app.

use super::learn::RouteList;
use super::{initials, Icon, Logo};
use crate::i18n::{t, Lang};
use crate::svg;
use crate::types::{MapData, MapGate, MapModule, TrackDto};
use leptos::prelude::*;
use leptos_meta::{Link, Meta, Title};
use std::collections::HashMap;

#[component]
pub fn LandingView() -> impl IntoView {
    landing(Lang::Az)
}

#[component]
pub fn LandingEnView() -> impl IntoView {
    provide_context(Lang::En);
    landing(Lang::En)
}

/// Week bars of "how a programme runs" (14 weeks), one rule per row.
fn week_class(row: usize, w: u32) -> &'static str {
    match row {
        0 if w <= 12 => "on",
        1 if (2..=13).contains(&w) => "mark",
        2 if (3..=13).contains(&w) => {
            if w % 2 == 1 {
                "mark"
            } else {
                "on"
            }
        }
        3 if w == 14 => "time",
        _ => "off",
    }
}

/// Demo modules: (code, track, column, state, progress, xp).
const DEMO: [(&str, &str, i32, &str, f64, i32); 14] = [
    ("p1", "p", 0, "done", 1.0, 60),
    ("p2", "p", 1, "done", 1.0, 60),
    ("p3", "p", 2, "done", 1.0, 80),
    ("p4", "p", 3, "in_progress", 0.6, 80),
    ("b1", "b", 0, "done", 1.0, 40),
    ("b2", "b", 1, "done", 1.0, 60),
    ("b3", "b", 2, "open", 0.0, 60),
    ("b4", "b", 3, "locked", 0.0, 80),
    ("t1", "t", 1, "done", 1.0, 60),
    ("t2", "t", 2, "open", 0.0, 60),
    ("t3", "t", 3, "locked", 0.0, 80),
    ("d1", "d", 2, "open", 0.0, 40),
    ("d2", "d", 3, "locked", 0.0, 60),
    ("d3", "d", 4, "locked", 0.0, 60),
];
const EDGES: [(&str, &str); 17] = [
    ("p1", "p2"),
    ("p2", "p3"),
    ("p3", "p4"),
    ("b1", "b2"),
    ("b2", "b3"),
    ("b3", "b4"),
    ("p1", "b2"),
    ("p1", "t1"),
    ("t1", "t2"),
    ("t2", "t3"),
    ("p2", "t2"),
    ("b2", "d1"),
    ("d1", "d2"),
    ("p4", "d2"),
    ("d2", "d3"),
    ("b4", "d3"),
    ("t3", "d3"),
];

fn demo_id(code: &str) -> i64 {
    let lane = match &code[..1] {
        "p" => 1,
        "b" => 2,
        "t" => 3,
        _ => 4,
    };
    lane * 10 + code[1..].parse::<i64>().unwrap_or(0)
}

/// Demo programme map limited to some tracks and columns.
fn demo_map(l: Lang, lanes: &[&str], cols: (i32, i32)) -> MapData {
    let tracks = lanes
        .iter()
        .enumerate()
        .map(|(i, c)| TrackDto {
            id: i as i64 + 1,
            name: t(l, &format!("land.lane_{c}")).to_string(),
            color: String::new(),
            position: i as i32,
        })
        .collect::<Vec<_>>();
    let track_of = |c: &str| lanes.iter().position(|x| *x == c).map(|i| i as i64 + 1);
    let modules: Vec<MapModule> = DEMO
        .iter()
        .filter(|m| m.2 >= cols.0 && m.2 <= cols.1)
        .filter_map(|m| {
            Some(MapModule {
                id: demo_id(m.0),
                track_id: track_of(m.1)?,
                title: t(l, &format!("land.m_{}", m.0)).to_string(),
                x: m.2,
                y: 0,
                xp: m.5,
                state: m.3.to_string(),
                check_kind: "none".into(),
                progress: m.4,
                summary: String::new(),
            })
        })
        .collect();
    let ids: Vec<i64> = modules.iter().map(|m| m.id).collect();
    let edges = EDGES
        .iter()
        .map(|(a, b)| (demo_id(b), demo_id(a)))
        .filter(|(m, p)| ids.contains(m) && ids.contains(p))
        .collect();
    let gates = [(1.5, true), (2.5, true), (3.5, false), (4.45, false)]
        .iter()
        .enumerate()
        .map(|(i, (at, passed))| MapGate {
            title: t(l, &format!("land.gate_{i}")).to_string(),
            at: *at,
            passed: *passed,
        })
        .collect();
    MapData {
        tracks,
        modules,
        edges,
        gates,
        personal: true,
        xp: 0,
        xp_total: 0,
    }
}

fn demo_svg(l: Lang, lanes: &[&str], cols: (i32, i32), label: &str) -> String {
    let d = demo_map(l, lanes, cols);
    let states: HashMap<String, String> = [
        ("done", "land.state_done"),
        ("in_progress", "land.state_current"),
        ("open", "land.state_open"),
        ("locked", "land.state_locked"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), t(l, v).to_string()))
    .collect();
    let txt = svg::MapText {
        label,
        xp: "XP",
        states: &states,
    };
    svg::kmap(&d, &txt, Some(demo_id("p4")), false)
}

fn hero_window(l: Lang) -> impl IntoView {
    let title = t(l, "land.win_title");
    let map = demo_svg(l, &["p", "b", "t"], (0, 3), title);
    let route = demo_map(l, &["p", "d"], (0, 3));
    let steps: Vec<MapModule> = route
        .modules
        .into_iter()
        .filter(|m| m.track_id == 1 || m.id == demo_id("d2"))
        .collect();
    view! {
        <figure class="window" aria-label=title>
            <div class="window__bar">
                <span class="avatar avatar--team avatar--sm" aria-hidden="true">"TL"</span>
                <span class="window__title">{title}</span>
                <span class="window__meta">{t(l, "land.win_meta")}</span>
            </div>
            <div class="window__body">
                <div class="hero-map" inner_html=map></div>
                <div class="hero-route"><RouteList modules=steps edges=vec![] /></div>
            </div>
            <div class="window__foot">
                <div class="stat"><span class="stat__label">{t(l, "land.win_f1")}</span><span class="stat__value">"6"<small>" / 14"</small></span></div>
                <div class="stat"><span class="stat__label">{t(l, "land.win_f2")}</span><span class="stat__value">"2"<small>" / 12"</small></span></div>
                <div class="stat"><span class="stat__label">{t(l, "land.win_f3")}</span><span class="stat__value t-time">{t(l, "land.win_f3v")}</span></div>
            </div>
        </figure>
    }
}

fn map_preview(l: Lang) -> AnyView {
    let map = demo_svg(l, &["p", "b", "t", "d"], (1, 4), t(l, "land.scr_0_tab"));
    view! { <div class="window"><div class="window__body"><div class="kmap" inner_html=map></div></div></div> }.into_any()
}

fn review_preview(l: Lang) -> AnyView {
    let vals = [5, 4, 4, 3];
    view! {
        <div class="window">
            <div class="window__bar"><span class="window__title">{t(l, "land.p_task")}</span><span class="window__meta">{t(l, "land.p_task_meta")}</span></div>
            <div class="window__body">
                <div class="rubric">
                    {vals.into_iter().enumerate().map(|(i, v)| view! {
                        <div class="rubric__row">
                            <span class="rubric__name">{t(l, &format!("land.crit_{i}"))}</span>
                            <span class="rubric__score"><b>{v}</b>" / 5"</span>
                            <div class="rubric__scale" aria-hidden="true">
                                {(0..=5).map(|k| view! {
                                    <span class={if k > 0 && k < v { "rubric__pip rubric__pip--filled pip-static" } else { "rubric__pip pip-static" }} aria-pressed=(k == v).then_some("true")>{k}</span>
                                }).collect_view()}
                            </div>
                        </div>
                    }).collect_view()}
                </div>
                <div class="rubric__total"><span class="t-2">{t(l, "land.p_total")}</span><span class="mono"><b class="total-figure">"16"</b>" / 20"</span></div>
                <div class="actions">
                    <span class="btn btn--primary btn--sm"><Icon name="check" class="icon--16" />{t(l, "land.p_accept")}</span>
                    <span class="btn btn--secondary btn--sm">{t(l, "land.p_rework")}</span>
                </div>
            </div>
        </div>
    }
    .into_any()
}

/// (name, team, xp, quality, on time, you)
const PEOPLE: [(&str, &str, u32, u32, u32, bool); 5] = [
    ("Nigar Həsənova", "Tusi Lab", 380, 448, 60, false),
    ("Kamran Rzayev", "Pycore", 400, 420, 50, false),
    ("Aysel Məmmədova", "Tusi Lab", 360, 412, 60, true),
    ("Fidan Əsgərova", "EcoRoute", 340, 405, 60, false),
    ("Orxan Nəbiyev", "AgroSens", 360, 380, 50, false),
];

fn rank_preview(l: Lang) -> AnyView {
    view! {
        <div class="window">
            <div class="window__body window__body--flush">
                <table class="table rank-table">
                    <thead><tr><th class="col-place">"#"</th><th>{t(l, "land.p_rank")}</th><th class="num">{t(l, "land.p_total")}</th></tr></thead>
                    <tbody>
                        {PEOPLE.iter().enumerate().map(|(i, p)| view! {
                            <tr aria-current=p.5.then_some("true")>
                                <td class="mono t-3">{i + 1}</td>
                                <td>
                                    <span class="who">
                                        <span class=if p.5 { "avatar avatar--sm avatar--you" } else { "avatar avatar--sm" } aria-hidden="true">{initials(p.0)}</span>
                                        <span class="min0">
                                            <span class="who__name">{p.0}</span>" "<span class="who__sub">{p.1}</span>
                                            <span class="score-bar score-bar--preview">
                                                <span class="score-bar__part" style=format!("--w:{}", p.2)></span>
                                                <span class="score-bar__part score-bar__part--2" style=format!("--w:{}", p.3)></span>
                                                <span class="score-bar__part score-bar__part--3" style=format!("--w:{}", p.4)></span>
                                                <span class="score-bar__part score-bar__part--rest" style="--w:200"></span>
                                            </span>
                                        </span>
                                    </span>
                                </td>
                                <td class="num">{p.2 + p.3 + p.4}</td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
        </div>
    }
    .into_any()
}

/// Heatmap rows: (team, levels, late columns).
const HEAT: [(&str, [u8; 14], &[usize]); 8] = [
    ("Pycore", [4, 4, 4, 3, 4, 4, 2, 0, 4, 3, 0, 2, 0, 0], &[]),
    ("Tusi Lab", [4, 4, 4, 2, 4, 4, 1, 0, 4, 1, 0, 1, 0, 0], &[]),
    ("EcoRoute", [4, 4, 4, 2, 4, 4, 2, 0, 4, 2, 0, 0, 0, 0], &[]),
    ("AgroSens", [4, 4, 4, 1, 4, 4, 3, 0, 4, 2, 0, 1, 0, 0], &[]),
    ("Dilmanc", [4, 4, 3, 1, 4, 4, 1, 0, 4, 1, 0, 0, 0, 0], &[]),
    (
        "Nar Health",
        [4, 4, 4, 1, 4, 3, 1, 0, 4, 0, 0, 1, 0, 0],
        &[],
    ),
    ("Lövhə", [4, 3, 1, 0, 4, 2, 0, 0, 2, 0, 0, 0, 0, 0], &[2]),
    (
        "KassaPro",
        [4, 3, 1, 0, 3, 2, 0, 0, 2, 0, 0, 0, 0, 0],
        &[2, 5],
    ),
];

fn panel_preview(l: Lang) -> AnyView {
    let cols = [0usize, 1, 2, 3, 4, 5, 6, 8, 9, 11];
    view! {
        <div class="window">
            <div class="window__bar"><span class="window__title">{t(l, "land.p_heat")}</span></div>
            <div class="window__body">
                <div class="heat">
                    <table class="heat__table" aria-hidden="true">
                        <tbody>
                            {HEAT.iter().map(|(team, v, late)| view! {
                                <tr>
                                    <th>{*team}</th>
                                    {cols.iter().map(|i| view! { <td class="heat__cell" data-v=v[*i].to_string() data-late=late.contains(i).then_some("")></td> }).collect_view()}
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
                <p class="meta mt-4">
                    {t(l, "land.p_risk")}": "<span class="t-time">{format!("KassaPro, {}", t(l, "land.p_late"))}</span>{format!(". Lövhə, {}", t(l, "land.p_quiet"))}
                </p>
            </div>
        </div>
    }
    .into_any()
}

fn stage(l: Lang) -> impl IntoView {
    let ring = svg::ring(18, 96, 7, false, true, "00:42");
    view! {
        <figure class="stage" aria-label=t(l, "land.stage_team")>
            <div class="stage__slide">
                <p class="stage__slide-sub">{t(l, "land.stage_sub")}</p>
                <p class="stage__slide-title">{t(l, "land.stage_title")}</p>
            </div>
            <div class="stage__timer"><span class="stage__ring" inner_html=ring></span><span class="mono stage__time">"00:42"</span></div>
            <figcaption class="stage__team">{t(l, "land.stage_team")}</figcaption>
        </figure>
    }
}

const WHO_ICONS: [&str; 4] = ["graduation-cap", "building-2", "briefcase", "code-xml"];
const DD_ICONS: [&str; 4] = ["qr-code", "timer", "layout-dashboard", "trophy"];
const PLAN_ITEMS: [usize; 4] = [5, 5, 5, 4];
const PRICES: [Option<&str>; 4] = [Some("0"), Some("49"), Some("149"), None];
const SECTIONS: [&str; 6] = [
    "#proses",
    "#ekranlar",
    "#kim-ucun",
    "#demoday",
    "#paketler",
    "#suallar",
];

fn landing(l: Lang) -> impl IntoView {
    let en = l == Lang::En;
    let home = if en { "/en" } else { "/" };
    let other = if en { "/" } else { "/en" };
    let other_lang = if en { "az" } else { "en" };
    let tab = RwSignal::new(0usize);
    let nav = move || {
        SECTIONS
            .iter()
            .enumerate()
            .map(|(i, h)| view! { <a href=*h>{t(l, &format!("land.nav_{i}"))}</a> })
            .collect_view()
    };
    let previews: [fn(Lang) -> AnyView; 4] =
        [map_preview, review_preview, rank_preview, panel_preview];
    view! {
        <Title text=t(l, "land.meta_title") />
        <Meta name="description" content=t(l, "land.meta_desc") />
        <Link rel="alternate" hreflang=other_lang href=other />
        <div class="site">
            <a class="skip" href="#main">{t(l, "common.skip")}</a>
            {view! {
            <header class="site-header">
                <div class="wrap site-header__in">
                    <a class="site-header__brand" href=home rel="external" aria-label="munsif.im"><Logo h=32 /></a>
                    <nav class="site-nav" aria-label=t(l, "land.sections")>{nav()}</nav>
                    <div class="site-header__end">
                        <a class="site-header__lang" href=other rel="external" hreflang=other_lang title=t(l, "land.other_name")>{t(l, "land.other_label")}</a>
                        <button class="btn btn--icon" type="button" data-theme-toggle aria-label=t(l, "land.theme") title=t(l, "land.theme")>
                            <span class="theme-ico theme-ico--sun"><Icon name="sun" /></span>
                            <span class="theme-ico theme-ico--moon"><Icon name="moon" /></span>
                        </button>
                        <a class="site-header__login" href="/login" rel="external">{t(l, "land.login")}</a>
                        <a class="btn btn--primary site-header__cta" href="/request" rel="external">{t(l, "land.cta")}</a>
                        <details class="menu">
                            <summary class="btn btn--icon" aria-label=t(l, "land.menu")><Icon name="menu" /></summary>
                            <div class="menu__panel">
                                {nav()}
                                <a href=other rel="external" hreflang=other_lang>{t(l, "land.other_name")}</a>
                                <a href="/login" rel="external">{t(l, "land.login")}</a>
                                <a class="btn btn--primary" href="/request" rel="external">{t(l, "land.cta")}</a>
                            </div>
                        </details>
                    </div>
                </div>
            </header>
            }.into_any()}

            <main id="main">
                {view! {
                <section class="hero">
                    <div class="wrap hero__grid">
                        <div>
                            <h1 class="hero__title enter">{t(l, "land.hero_a")}<span class="nowrap">{t(l, "land.hero_b")}</span>{t(l, "land.hero_c")}</h1>
                            <p class="hero__sub enter" style="--i:1">{t(l, "land.hero_sub")}</p>
                            <div class="hero__actions enter" style="--i:2">
                                <a class="btn btn--primary btn--lg" href="/request" rel="external">{t(l, "land.cta")}</a>
                                <a class="btn btn--secondary btn--lg" href="#ekranlar">{t(l, "land.demo")}</a>
                            </div>
                        </div>
                        <div class="enter" style="--i:3">{hero_window(l)}</div>
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="section" id="proses">
                    <div class="wrap">
                        <div class="section__head"><h2 class="section__title">{t(l, "land.run_title")}</h2><p class="section__lead">{t(l, "land.run_lead")}</p></div>
                        <div class="run">
                            {(0..4).map(|i| view! {
                                <div class="run__row">
                                    <div>
                                        <p class="run__name"><span class="run__no">{format!("0{}", i + 1)}</span>{t(l, &format!("land.run_{i}_name"))}<span class="meta fs-14">{t(l, &format!("land.run_{i}_what"))}</span></p>
                                        <p class="run__text">{t(l, &format!("land.run_{i}_text"))}</p>
                                    </div>
                                    <div class="weeks" aria-hidden="true">{(1..=14).map(|w| view! { <i class=week_class(i, w)></i> }).collect_view()}</div>
                                </div>
                            }).collect_view()}
                            <div class="axis-row">
                                <span class="meta">{t(l, "land.axis")}</span>
                                <div class="axis" aria-hidden="true">{(1..=14).map(|w| view! { <span>{w}</span> }).collect_view()}</div>
                            </div>
                        </div>
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="section" id="ekranlar">
                    <div class="wrap screens">
                        <div class="section__head mb-0"><h2 class="section__title">{t(l, "land.screens_title")}</h2><p class="section__lead">{t(l, "land.screens_lead")}</p></div>
                        <div class="tabs screens__tabs" role="tablist" aria-label=t(l, "land.screens_title")>
                            {(0..4).map(|i| view! {
                                <button class="tabs__tab" type="button" role="tab" id=format!("st-{i}") aria-controls=format!("sp-{i}")
                                    aria-selected=move || (tab.get() == i).to_string() on:click=move |_| tab.set(i)>
                                    {t(l, &format!("land.scr_{i}_tab"))}
                                </button>
                            }).collect_view()}
                        </div>
                        {(0..4).map(|i| view! {
                            <div class="screen-panel" role="tabpanel" id=format!("sp-{i}") aria-labelledby=format!("st-{i}") hidden=move || tab.get() != i>
                                <div class="screen-panel__text">
                                    <h3>{t(l, &format!("land.scr_{i}_h"))}</h3>
                                    <p>{t(l, &format!("land.scr_{i}_p"))}</p>
                                    <ul>{(0..3).map(|n| view! { <li><Icon name="check" class="icon--16" /><span>{t(l, &format!("land.scr_{i}_i{n}"))}</span></li> }).collect_view()}</ul>
                                </div>
                                {previews[i](l)}
                            </div>
                        }).collect_view()}
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="section" id="kim-ucun">
                    <div class="wrap">
                        <div class="section__head"><h2 class="section__title">{t(l, "land.who_title")}</h2></div>
                        <div class="who-list">
                            {WHO_ICONS.iter().enumerate().map(|(i, ic)| view! {
                                <div class="who-list__row">
                                    <p class="who-list__name"><Icon name=ic />{t(l, &format!("land.who_{i}_name"))}</p>
                                    <p class="who-list__text">{t(l, &format!("land.who_{i}_text"))}</p>
                                    <p class="who-list__ex">{t(l, &format!("land.who_{i}_ex"))}</p>
                                </div>
                            }).collect_view()}
                        </div>
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="section" id="demoday">
                    <div class="wrap dd">
                        <div>
                            <div class="section__head mb-8"><h2 class="section__title">{t(l, "land.dd_title")}</h2><p class="section__lead">{t(l, "land.dd_lead")}</p></div>
                            <div class="dd__list">
                                {DD_ICONS.iter().enumerate().map(|(i, ic)| view! {
                                    <div class="dd__item"><Icon name=ic /><p><b>{t(l, &format!("land.dd_{i}_b"))}</b><span>{t(l, &format!("land.dd_{i}_t"))}</span></p></div>
                                }).collect_view()}
                            </div>
                            <div class="hero__actions">
                                <a class="btn btn--primary" href="/demoday/live" rel="external">{t(l, "land.dd_coord_btn")}</a>
                                <a class="btn btn--secondary" href="/t" rel="external">{t(l, "land.dd_team_btn")}</a>
                            </div>
                        </div>
                        {stage(l)}
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="section" id="paketler">
                    <div class="wrap">
                        <div class="section__head"><h2 class="section__title">{t(l, "land.pricing_title")}</h2><p class="section__lead">{t(l, "land.pricing_lead")}</p></div>
                        <div class="plans">
                            {(0..4).map(|i| {
                                let href = if i == 3 { "mailto:hello@munsif.im?subject=munsif.im%20Business" } else { "/request" };
                                view! {
                                    <article class="card plan">
                                        <div><h3 class="plan__name">{t(l, &format!("land.plan_{i}_name"))}</h3><p class="plan__for">{t(l, &format!("land.plan_{i}_for"))}</p></div>
                                        <p class="plan__price">
                                            {match PRICES[i] {
                                                Some(p) => view! {
                                                    <span class="plan__amount">{format!("{p} ₼")}</span>
                                                    {(i > 0).then(|| view! { <span class="plan__per">{t(l, &format!("land.plan_{i}_per"))}</span> })}
                                                }.into_any(),
                                                None => view! { <span class="plan__amount plan__amount--text">{t(l, "land.custom")}</span> }.into_any(),
                                            }}
                                        </p>
                                        <p class="plan__lead">{t(l, &format!("land.plan_{i}_lead"))}</p>
                                        <div class="plan__body">
                                            <ul class="plan__list">{(0..PLAN_ITEMS[i]).map(|n| view! { <li><Icon name="check" class="icon--16" /><span>{t(l, &format!("land.plan_{i}_i{n}"))}</span></li> }).collect_view()}</ul>
                                            <a class=if i == 0 { "btn btn--primary btn--block" } else { "btn btn--secondary btn--block" } href=href rel="external">{t(l, &format!("land.plan_{i}_btn"))}</a>
                                        </div>
                                    </article>
                                }
                            }).collect_view()}
                        </div>
                        <p class="meta plans__note">{t(l, "land.pricing_note")}</p>
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="section" id="giris">
                    <div class="wrap">
                        <div class="section__head"><h2 class="section__title">{t(l, "land.sign_title")}</h2><p class="section__lead">{t(l, "land.sign_lead")}</p></div>
                        <div class="signin">
                            <form class="card" action="/join" method="get">
                                <h3>{t(l, "land.code_title")}</h3>
                                <p>{t(l, "land.code_text")}</p>
                                <label class="field">
                                    <span class="field__label">{t(l, "land.code_label")}</span>
                                    <span class="input-group input-group--wrap">
                                        <input class="input" name="code" autocomplete="off" autocapitalize="characters" placeholder=t(l, "land.code_ph") required />
                                        <button class="btn btn--primary" type="submit">{t(l, "land.code_btn")}</button>
                                    </span>
                                </label>
                                <p class="meta">{t(l, "land.judge_note")}</p>
                            </form>
                            <div class="card">
                                <h3>{t(l, "land.acc_title")}</h3>
                                <p>{t(l, "land.acc_text")}</p>
                                <div><a class="btn btn--secondary" href="/login" rel="external">{t(l, "land.acc_btn")}</a></div>
                            </div>
                        </div>
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="section" id="suallar">
                    <div class="wrap">
                        <div class="section__head"><h2 class="section__title">{t(l, "land.faq_title")}</h2></div>
                        <div class="faq">
                            {(0..5).map(|i| view! {
                                <details open=i == 0>
                                    <summary>{t(l, &format!("land.faq_{i}_q"))}<Icon name="chevron-down" /></summary>
                                    <p>{t(l, &format!("land.faq_{i}_a"))}</p>
                                </details>
                            }).collect_view()}
                        </div>
                    </div>
                </section>
                }.into_any()}

                {view! {
                <section class="final">
                    <div class="wrap">
                        <h2 class="final__title">{t(l, "land.final_title")}</h2>
                        <div class="final__actions">
                            <a class="btn btn--primary btn--lg" href="/request" rel="external">{t(l, "land.cta")}</a>
                            <a class="btn btn--secondary btn--lg" href="/login" rel="external">{t(l, "land.login")}</a>
                        </div>
                    </div>
                </section>
                }.into_any()}
            </main>

            {view! {
            <footer class="site-footer">
                <div class="wrap">
                    <div class="foot-grid">
                        <div class="foot-brand"><Logo h=32 /><p>{t(l, "land.foot_tag")}</p></div>
                        <div class="foot-col">
                            <h4>{t(l, "land.foot_product")}</h4>
                            {SECTIONS.iter().take(5).enumerate().map(|(i, h)| view! { <a href=*h>{t(l, &format!("land.nav_{i}"))}</a> }).collect_view()}
                        </div>
                        <div class="foot-col">
                            <h4>{t(l, "land.foot_platform")}</h4>
                            <a href="https://munsif.im">"munsif.im"</a>
                            <a href="https://munsif.az">"munsif.az"</a>
                            <a href="/login" rel="external">{t(l, "land.login")}</a>
                        </div>
                        <div class="foot-col">
                            <h4>{t(l, "land.foot_contact")}</h4>
                            <a href="mailto:hello@munsif.im">"hello@munsif.im"</a>
                            <a href="/request" rel="external">{t(l, "land.cta")}</a>
                            <a href=other rel="external" hreflang=other_lang>{t(l, "land.other_name")}</a>
                        </div>
                    </div>
                    <div class="foot-base"><span>{format!("© {} {}", t(l, "land.footer_copy"), t(l, "land.rights"))}</span><span>{t(l, "land.read_as")}</span></div>
                </div>
            </footer>
            }.into_any()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_map_has_edges_and_gates() {
        let d = demo_map(Lang::Az, &["p", "b", "t"], (0, 3));
        assert_eq!(d.modules.len(), 11);
        assert!(d.edges.iter().all(|(m, p)| m != p));
        assert_eq!(d.gates.len(), 4);
        let s = demo_svg(Lang::En, &["p", "b", "t", "d"], (1, 4), "Map");
        assert!(s.contains("kmap__node--current"));
        assert!(s.contains("User testing"));
    }

    #[test]
    #[allow(clippy::needless_range_loop)]
    fn landing_keys_exist_for_all_indexes() {
        for l in [Lang::Az, Lang::En] {
            for i in 0..6 {
                assert_ne!(t(l, &format!("land.nav_{i}")), "?");
            }
            for i in 0..4 {
                for f in ["name", "what", "text"] {
                    assert_ne!(t(l, &format!("land.run_{i}_{f}")), "?");
                }
                for f in ["tab", "h", "p", "i0", "i1", "i2"] {
                    assert_ne!(t(l, &format!("land.scr_{i}_{f}")), "?");
                }
                for f in ["name", "text", "ex"] {
                    assert_ne!(t(l, &format!("land.who_{i}_{f}")), "?");
                }
                assert_ne!(t(l, &format!("land.dd_{i}_b")), "?");
                for n in 0..PLAN_ITEMS[i] {
                    assert_ne!(t(l, &format!("land.plan_{i}_i{n}")), "?");
                }
                for f in ["name", "for", "lead", "btn"] {
                    assert_ne!(t(l, &format!("land.plan_{i}_{f}")), "?");
                }
                assert_ne!(t(l, &format!("land.crit_{i}")), "?");
                assert_ne!(t(l, &format!("land.gate_{i}")), "?");
            }
            for i in 1..3 {
                assert_ne!(t(l, &format!("land.plan_{i}_per")), "?");
            }
            for i in 0..5 {
                assert_ne!(t(l, &format!("land.faq_{i}_q")), "?");
                assert_ne!(t(l, &format!("land.faq_{i}_a")), "?");
            }
            for m in DEMO {
                assert_ne!(t(l, &format!("land.m_{}", m.0)), "?");
            }
        }
    }
}
