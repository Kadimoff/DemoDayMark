//! Projector screens without controls: `/o/<slug>/stage`, `/timer`,
//! `/speaker`, `/reveal`. Only clicker keys (arrows, PageUp/PageDown, for a
//! coordinator of the org), `F` (fullscreen) and `M` (sound) work, plus two
//! small icons that appear while the mouse moves and hide again.

use super::super::client::{self, Beeper, Clock};
use super::super::i18n::tr;
use super::{clock_text, lang, phase_key, urgency, view_of, Ring};
use domain::demoday::api::{PublicState, StagePayload, WsMsg};
use domain::demoday::reveal::RevealPublic;
use domain::demoday::timer::Phase;
use leptos::prelude::*;
use leptos_meta::{Script, Stylesheet, Title};
use leptos_router::hooks::use_params_map;

#[derive(Clone, Copy)]
struct Screen {
    slug: Signal<String>,
    stage: RwSignal<Option<StagePayload>>,
    reveal: RwSignal<Option<RevealPublic>>,
    can_control: RwSignal<bool>,
    clock: Clock,
    connected: RwSignal<bool>,
    missing: RwSignal<bool>,
}

fn use_screen(tick_ms: u64) -> Screen {
    let params = use_params_map();
    let slug = Signal::derive(move || params.with(|p| p.get("slug").unwrap_or_default()));
    let s = Screen {
        slug,
        stage: RwSignal::new(None),
        reveal: RwSignal::new(None),
        can_control: RwSignal::new(false),
        clock: Clock::new(tick_ms),
        connected: RwSignal::new(false),
        missing: RwSignal::new(false),
    };
    Effect::new(move |_| {
        let slug = s.slug.get();
        if slug.is_empty() {
            return;
        }
        let refetch = move || {
            let slug = s.slug.get_untracked();
            leptos::task::spawn_local(async move {
                match client::get::<PublicState>(&format!("/dd/api/o/{slug}/state")).await {
                    Ok(p) => {
                        s.clock.sync(p.stage.server_now);
                        s.stage.try_set(Some(p.stage));
                        s.reveal.try_set(Some(p.reveal));
                        s.can_control.try_set(p.can_control);
                        s.missing.try_set(false);
                    }
                    Err(f) if f.status == 404 => {
                        s.missing.try_set(true);
                    }
                    Err(_) => {}
                }
            });
        };
        refetch();
        let live = client::live(
            format!("o={slug}"),
            move |m| match m {
                WsMsg::Hello {
                    server_now,
                    stage,
                    reveal,
                    can_control,
                } => {
                    s.clock.sync(server_now);
                    s.stage.try_set(Some(stage));
                    s.reveal.try_set(Some(reveal));
                    s.can_control.try_set(can_control);
                }
                WsMsg::Stage { stage } => {
                    s.clock.sync(stage.server_now);
                    s.stage.try_set(Some(stage));
                }
                WsMsg::Reveal { reveal } => {
                    s.reveal.try_set(Some(reveal));
                }
                WsMsg::Pong { server_now } => s.clock.sync(server_now),
                WsMsg::Config => refetch(),
                _ => {}
            },
            refetch,
        );
        Effect::new(move |_| s.connected.set(live.connected.get()));
    });
    s
}

/// `F`, `M` and clicker keys; returns (sound on, icons visible).
fn keys(s: Screen, beeper: Beeper) -> (RwSignal<bool>, RwSignal<bool>) {
    let sound = RwSignal::new(client::storage_get("dd.sound").as_deref() != Some("0"));
    let icons = RwSignal::new(false);
    #[cfg(feature = "hydrate")]
    {
        let h = window_event_listener(leptos::ev::keydown, move |e| {
            let k = e.key();
            match k.as_str() {
                "f" | "F" => client::toggle_fullscreen(),
                "m" | "M" => {
                    beeper.unlock();
                    let v = !sound.get_untracked();
                    sound.set(v);
                    client::storage_set("dd.sound", if v { "1" } else { "0" });
                }
                "ArrowRight" | "ArrowLeft" | "PageDown" | "PageUp" => {
                    beeper.unlock();
                    if s.can_control.get_untracked() {
                        e.prevent_default();
                        let delta = if k == "ArrowRight" || k == "PageDown" {
                            1
                        } else {
                            -1
                        };
                        let slug = s.slug.get_untracked();
                        leptos::task::spawn_local(async move {
                            let _ = client::post::<serde_json::Value>(
                                &format!("/dd/api/o/{slug}/slide"),
                                serde_json::json!({ "delta": delta }),
                            )
                            .await;
                        });
                    }
                }
                _ => beeper.unlock(),
            }
        });
        on_cleanup(move || h.remove());
        let hide = StoredValue::new_local(None::<leptos::leptos_dom::helpers::TimeoutHandle>);
        let h2 = window_event_listener(leptos::ev::mousemove, move |_| {
            icons.set(true);
            if let Some(t) = hide.get_value() {
                t.clear();
            }
            let t = set_timeout_with_handle(
                move || icons.set(false),
                std::time::Duration::from_millis(2500),
            );
            hide.set_value(t.ok());
        });
        on_cleanup(move || h2.remove());
        let h3 = window_event_listener(leptos::ev::pointerdown, move |_| beeper.unlock());
        on_cleanup(move || h3.remove());
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (s, beeper);
    (sound, icons)
}

/// Sound and takeover effects follow the timer; nothing is broadcast per second.
fn sounds(s: Screen, beeper: Beeper, sound: RwSignal<bool>) {
    let last = StoredValue::new((Phase::Idle, -1i64));
    Effect::new(move |_| {
        let now = s.clock.now.get();
        let Some(st) = s.stage.get() else { return };
        let v = view_of(&st.timer, now);
        let (pk, pr) = last.get_value();
        last.set_value((v.kind, v.remaining));
        if !sound.get_untracked() || !st.show.sound || pr < 0 {
            return;
        }
        if v.kind != pk {
            if pk == Phase::Pitch && v.kind == Phase::Qa {
                beeper.chime();
            } else if v.kind == Phase::Done && (pk == Phase::Qa || pk == Phase::Pitch) {
                beeper.alarm();
            }
        } else if v.running && v.remaining != pr && (1..=5).contains(&v.remaining) {
            beeper.tick();
        }
    });
}

#[component]
fn Icons(sound: RwSignal<bool>, icons: RwSignal<bool>, beeper: Beeper) -> impl IntoView {
    let l = lang();
    view! {
        <div class="dd-icons" hidden=move || !icons.get()>
            <button
                type="button"
                class="dd-icon"
                aria-label=move || tr(l, if sound.get() { "dd.screen.sound_off" } else { "dd.screen.sound_on" })
                title="M"
                on:click=move |_| {
                    beeper.unlock();
                    let v = !sound.get_untracked();
                    sound.set(v);
                    client::storage_set("dd.sound", if v { "1" } else { "0" });
                }
            >
                <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M11 5 6 9H3v6h3l5 4z" />
                    {move || if sound.get() {
                        view! { <path d="M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13" /> }.into_any()
                    } else {
                        view! { <path d="m16 9 5 6M21 9l-5 6" /> }.into_any()
                    }}
                </svg>
            </button>
            <button type="button" class="dd-icon" aria-label=tr(l, "dd.screen.fullscreen") title="F" on:click=move |_| client::toggle_fullscreen()>
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" /></svg>
            </button>
        </div>
    }
    .into_any()
}

#[component]
fn Missing(s: Screen) -> impl IntoView {
    let l = lang();
    move || {
        s.missing.get().then(|| {
            view! { <div class="dd-screen-msg"><p>{tr(l, "dd.screen.missing")}</p></div> }
        })
    }
}

/// Big timer (no presentation): ring, clock, phase, team.
#[component]
fn BigTimer(s: Screen) -> impl IntoView {
    let l = lang();
    let v = Memo::new(move |_| {
        s.stage
            .get()
            .map(|st| view_of(&st.timer, s.clock.now.get()))
    });
    let frac = Signal::derive(move || {
        v.get()
            .map(|v| {
                if v.phase_total > 0 {
                    v.remaining_exact / v.phase_total as f64
                } else {
                    0.0
                }
            })
            .unwrap_or(1.0)
    });
    let cls = Signal::derive(move || {
        v.get()
            .map(|v| {
                format!(
                    "{} {}",
                    urgency(&v),
                    if v.kind == Phase::Qa { "is-qa" } else { "" }
                )
            })
            .unwrap_or_default()
    });
    view! {
        <div class="dd-big">
            <div class="dd-big__ring">
                <Ring frac=frac class=cls />
                <div class="dd-big__center">
                    <span class=move || format!("dd-big__clock {}", v.get().map(|v| urgency(&v)).unwrap_or(""))>
                        {move || v.get().map(|v| clock_text(v.remaining)).unwrap_or_else(|| "3:00".into())}
                    </span>
                    <span class="dd-big__phase">{move || v.get().map(|v| tr(l, phase_key(v.kind))).unwrap_or("")}</span>
                </div>
            </div>
            <div class="dd-big__team">
                {move || match s.stage.get().and_then(|st| st.team) {
                    Some(t) => view! {
                        <p class="dd-big__name">{t.name}</p>
                        <p class="dd-big__project">{t.project}</p>
                        <p class="dd-big__meta">{format!("{} / {}", t.index, t.total)}</p>
                    }.into_any(),
                    None => {
                        let next = s.stage.get().and_then(|st| st.show.next);
                        view! {
                            <p class="dd-big__event">{move || s.stage.get().map(|st| st.event_name).unwrap_or_default()}</p>
                            {next.map(|n| view! { <p class="dd-big__meta">{format!("{}: {}", tr(l, "dd.screen.next"), n.name)}</p> })}
                        }.into_any()
                    }
                }}
            </div>
        </div>
    }
    .into_any()
}

/// Last five seconds: the timer takes over the screen; then a short phase flash.
#[component]
fn Takeover(s: Screen) -> impl IntoView {
    let l = lang();
    let state = Memo::new(move |_| {
        let st = s.stage.get()?;
        if !st.show.last5 || !st.timer.visible {
            return None;
        }
        let v = view_of(&st.timer, s.clock.now.get());
        let pitch = st.timer.pitch_sec as f64;
        let end = (st.timer.pitch_sec + st.timer.qa_sec) as f64;
        if v.running && matches!(v.kind, Phase::Pitch | Phase::Qa) && (1..=5).contains(&v.remaining)
        {
            Some((v.remaining.to_string(), "is-count", ""))
        } else if v.kind == Phase::Qa && v.position - pitch < 2.0 && st.timer.running {
            Some((String::new(), "is-flash", "dd.phase.qa"))
        } else if v.kind == Phase::Done && v.position - end < 3.0 && st.timer.running {
            Some((String::new(), "is-flash is-end", "dd.screen.time_up"))
        } else {
            None
        }
    });
    move || {
        state.get().map(|(n, cls, key)| {
            view! {
                <div class=format!("dd-takeover {cls}") aria-live="assertive">
                    {if n.is_empty() {
                        view! { <p class="dd-takeover__word">{tr(l, key)}</p> }.into_any()
                    } else {
                        view! {
                            <div class="dd-takeover__ring"><span class="dd-takeover__num">{n.clone()}</span></div>
                        }.into_any()
                    }}
                </div>
            }
        })
    }
}

/// Floating timer bubble over the presentation.
#[component]
fn Bubble(s: Screen) -> impl IntoView {
    let l = lang();
    let v = Memo::new(move |_| {
        s.stage
            .get()
            .map(|st| view_of(&st.timer, s.clock.now.get()))
    });
    let frac = Signal::derive(move || {
        v.get()
            .map(|v| {
                if v.phase_total > 0 {
                    v.remaining_exact / v.phase_total as f64
                } else {
                    0.0
                }
            })
            .unwrap_or(1.0)
    });
    let cls = Signal::derive(move || {
        v.get()
            .map(|v| {
                format!(
                    "{} {}",
                    urgency(&v),
                    if v.kind == Phase::Qa { "is-qa" } else { "" }
                )
            })
            .unwrap_or_default()
    });
    let label =
        Signal::derive(move || v.get().map(|v| clock_text(v.remaining)).unwrap_or_default());
    view! {
        <div class="dd-bubble" hidden=move || v.get().map(|v| v.kind == Phase::Idle).unwrap_or(true)>
            <Ring frac=frac class=cls label=label />
            <span class="dd-bubble__phase">{move || v.get().map(|v| tr(l, phase_key(v.kind))).unwrap_or("")}</span>
        </div>
    }
    .into_any()
}

fn pres_of(st: &StagePayload) -> Option<(String, i64)> {
    if st.show.mode == "timer" {
        return None;
    }
    st.show
        .pres
        .as_ref()
        .map(|p| (p.url.clone(), st.show.slide))
}

/// Draws the current slide (and, for the speaker, the next one) whenever it changes.
fn slides(s: Screen, canvas: &'static str, offset: i64) {
    Effect::new(move |_| {
        let Some((url, slide)) = s.stage.get().as_ref().and_then(pres_of) else {
            return;
        };
        #[cfg(feature = "hydrate")]
        leptos::task::spawn_local(async move {
            client::pdf_show(canvas, &url, slide + offset).await;
        });
        #[cfg(not(feature = "hydrate"))]
        let _ = (url, slide, canvas, offset);
    });
}

#[component]
fn ScreenHead(title: &'static str) -> impl IntoView {
    let l = lang();
    view! {
        <Title text=format!("{} | munsif.im", tr(l, title)) />
        <Stylesheet id="dd-css" href=format!("/style/demoday.css?v={}", crate::ASSET_VERSION) />
    }
    .into_any()
}

#[component]
pub fn StageView() -> impl IntoView {
    let s = use_screen(200);
    let beeper = Beeper::new();
    let (sound, icons) = keys(s, beeper);
    sounds(s, beeper, sound);
    slides(s, "dd-slide", 0);
    let has_pres = Memo::new(move |_| s.stage.get().as_ref().and_then(pres_of).is_some());
    view! {
        <ScreenHead title="dd.screen.stage" />
        <Script type_="module" src="/dd/pdfview.js" />
        <div class="dd-screen dd-stage" data-screen="stage">
            <Missing s />
            <div class="dd-stage__deck" hidden=move || !has_pres.get()>
                <canvas id="dd-slide" class="dd-stage__canvas"></canvas>
                <Bubble s />
                <p class="dd-stage__team">{move || s.stage.get().and_then(|st| st.team).map(|t| t.name).unwrap_or_default()}</p>
            </div>
            <div class="dd-stage__timer" hidden=move || has_pres.get()>
                <BigTimer s />
            </div>
            <Takeover s />
            <Icons sound icons beeper />
            <span class="dd-offline" hidden=move || s.connected.get()>{tr(lang(), "dd.conn.retry")}</span>
        </div>
    }
    .into_any()
}

#[component]
pub fn TimerScreen() -> impl IntoView {
    let s = use_screen(200);
    let beeper = Beeper::new();
    let (sound, icons) = keys(s, beeper);
    sounds(s, beeper, sound);
    view! {
        <ScreenHead title="dd.screen.timer" />
        <div class="dd-screen dd-stage" data-screen="timer">
            <Missing s />
            <div class="dd-stage__timer"><BigTimer s /></div>
            <Takeover s />
            <Icons sound icons beeper />
            <span class="dd-offline" hidden=move || s.connected.get()>{tr(lang(), "dd.conn.retry")}</span>
        </div>
    }
    .into_any()
}

#[component]
pub fn SpeakerView() -> impl IntoView {
    let l = lang();
    let s = use_screen(250);
    let beeper = Beeper::new();
    let (_sound, icons) = keys(s, beeper);
    slides(s, "dd-sp-cur", 0);
    slides(s, "dd-sp-next", 1);
    let v = Memo::new(move |_| {
        s.stage
            .get()
            .map(|st| view_of(&st.timer, s.clock.now.get()))
    });
    view! {
        <ScreenHead title="dd.screen.speaker" />
        <Script type_="module" src="/dd/pdfview.js" />
        <div class="dd-screen dd-speaker" data-screen="speaker">
            <Missing s />
            <header class="dd-speaker__head">
                <span class=move || format!("dd-speaker__clock {}", v.get().map(|v| urgency(&v)).unwrap_or(""))>
                    {move || v.get().map(|v| clock_text(v.remaining)).unwrap_or_default()}
                </span>
                <span class="dd-speaker__phase">{move || v.get().map(|v| tr(l, phase_key(v.kind))).unwrap_or("")}</span>
                <span class="dd-speaker__team">{move || s.stage.get().and_then(|st| st.team).map(|t| t.name).unwrap_or_default()}</span>
                <span class="dd-speaker__slide">{move || s.stage.get().map(|st| format!("{} {}", tr(l, "dd.screen.slide"), st.show.slide)).unwrap_or_default()}</span>
            </header>
            <div class="dd-speaker__decks">
                <figure><canvas id="dd-sp-cur"></canvas><figcaption>{tr(l, "dd.screen.current")}</figcaption></figure>
                <figure class="is-next"><canvas id="dd-sp-next"></canvas><figcaption>{tr(l, "dd.screen.next_slide")}</figcaption></figure>
            </div>
            <Icons sound=RwSignal::new(false) icons beeper />
        </div>
    }
    .into_any()
}

#[component]
pub fn RevealView() -> impl IntoView {
    let l = lang();
    let s = use_screen(1000);
    let beeper = Beeper::new();
    let (_sound, icons) = keys(s, beeper);
    let rv = Memo::new(move |_| s.reveal.get());
    view! {
        <ScreenHead title="dd.screen.reveal" />
        <div class="dd-screen dd-reveal" data-screen="reveal">
            <Missing s />
            <p class="dd-reveal__event">{move || rv.get().map(|r| r.event_name).unwrap_or_default()}</p>
            {move || {
                let Some(r) = rv.get() else { return ().into_any() };
                if !r.enabled {
                    return view! { <div class="dd-reveal__wait"><p>{tr(l, "dd.reveal.soon")}</p></div> }.into_any();
                }
                let suspense = r.suspense.clone();
                let mut rows = r.revealed.clone();
                rows.sort_by_key(|e| e.rank);
                let max = r.max_total;
                let last: Vec<usize> = r.last.as_ref().map(|x| x.indices.clone()).unwrap_or_default();
                view! {
                    {suspense.map(|sp| view! {
                        <div class="dd-reveal__suspense" aria-live="polite">
                            <span class="dd-reveal__place">{domain::demoday::reveal::ordinal(sp.rank)}</span>
                            <span class="dd-reveal__label">{tr(l, "dd.reveal.place")}</span>
                        </div>
                    })}
                    <ol class="dd-reveal__list">
                        {rows.into_iter().map(|e| {
                            let fresh = last.contains(&e.index);
                            let w = e.score.map(|x| if max > 0.0 { (x / max * 100.0).clamp(2.0, 100.0) } else { 0.0 }).unwrap_or(0.0);
                            view! {
                                <li class=format!("dd-reveal__row{}{}", if fresh { " is-new" } else { "" }, if e.rank == 1 { " is-first" } else { "" })>
                                    <span class="dd-reveal__rank">{e.rank}</span>
                                    <span class="dd-reveal__who">
                                        <span class="dd-reveal__name">{e.name.clone()}</span>
                                        <span class="dd-reveal__project">{e.project.clone()}</span>
                                    </span>
                                    {e.score.map(|x| view! {
                                        <span class="dd-reveal__score">
                                            <span class="dd-reveal__bar"><span style=format!("width:{w:.1}%")></span></span>
                                            <b>{format!("{x:.2}")}</b>
                                        </span>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ol>
                }.into_any()
            }}
            <Icons sound=RwSignal::new(false) icons beeper />
        </div>
    }
    .into_any()
}
