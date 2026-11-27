//! DemoDay pages (Leptos, SSR + hydrate). Screens render a stable shell on
//! the server and fill in live data in the browser (REST + WebSocket).

pub mod admin;
pub mod juror;
pub mod screens;
pub mod team;

pub use admin::{HistoryView, LiveView, PultView, QrView, SetupView};
pub use juror::{JoinView, JurorView, PickView};
pub use screens::{RevealView, SpeakerView, StageView, TimerScreen};
pub use team::{TeamLoginView, TeamView};

use super::client::Fail;
use super::i18n::tr;
use crate::i18n::Lang;
use domain::demoday::timer::{self, Phase, TimerState, TimerView};
use leptos::prelude::*;

pub fn lang() -> Lang {
    use_context::<Lang>().unwrap_or_default()
}

/// Error text for a failed call (server key, or the generic one).
pub fn fail_text(l: Lang, f: &Fail) -> String {
    let base = tr(l, &f.key);
    let base = if base == "?" {
        let t = crate::i18n::t(l, &f.key);
        if t == "?" {
            tr(l, "dd.err.generic")
        } else {
            t
        }
    } else {
        base
    };
    if f.message.is_empty() {
        base.to_string()
    } else {
        format!("{base} {}", f.message)
    }
}

#[component]
pub fn ErrLine(err: RwSignal<Option<Fail>>) -> impl IntoView {
    let l = lang();
    move || {
        err.get().map(|f| {
            view! { <p class="dd-err" role="alert">{fail_text(l, &f)}</p> }
        })
    }
}

pub fn clock_text(sec: i64) -> String {
    timer::fmt_clock(sec)
}

pub fn phase_key(k: Phase) -> &'static str {
    match k {
        Phase::Idle => "dd.phase.idle",
        Phase::Pitch => "dd.phase.pitch",
        Phase::Qa => "dd.phase.qa",
        Phase::Done => "dd.phase.done",
    }
}

/// Urgency class: amber in the last 30 s, red in the last 10 s.
pub fn urgency(v: &TimerView) -> &'static str {
    if v.kind == Phase::Done {
        "is-done"
    } else if !matches!(v.kind, Phase::Pitch | Phase::Qa) {
        ""
    } else if v.remaining <= 10 {
        "is-crit"
    } else if v.remaining <= 30 {
        "is-warn"
    } else {
        ""
    }
}

pub fn view_of(t: &TimerState, now: i64) -> TimerView {
    timer::view(t, now)
}

/// The logo's countdown ring as the timer: arc = time left in the phase.
#[component]
pub fn Ring(
    #[prop(into)] frac: Signal<f64>,
    #[prop(into)] class: Signal<String>,
    #[prop(optional)] label: Option<Signal<String>>,
) -> impl IntoView {
    let c = 2.0 * std::f64::consts::PI * 44.0;
    view! {
        <svg class=move || format!("dd-ring {}", class.get()) viewBox="0 0 100 100" aria-hidden="true">
            <circle class="dd-ring__track" cx="50" cy="50" r="44" />
            <circle
                class="dd-ring__arc"
                cx="50"
                cy="50"
                r="44"
                transform="rotate(-90 50 50)"
                stroke-dasharray=move || format!("{:.2} {:.2}", (frac.get().clamp(0.0, 1.0)) * c, c)
            />
            {label.map(|lb| view! { <text class="dd-ring__label" x="50" y="50" text-anchor="middle" dominant-baseline="central">{move || lb.get()}</text> })}
        </svg>
    }
    .into_any()
}

/// Small connection indicator.
#[component]
pub fn Conn(connected: RwSignal<bool>) -> impl IntoView {
    let l = lang();
    view! {
        <span class=move || if connected.get() { "dd-conn is-on" } else { "dd-conn" } role="status">
            <span class="dd-conn__dot"></span>
            {move || if connected.get() { tr(l, "dd.conn.live") } else { tr(l, "dd.conn.retry") }}
        </span>
    }
    .into_any()
}

pub fn fmt2(v: Option<f64>) -> String {
    domain::demoday::scoring::fmt2(v)
}

/// "12.03.2026 18:40" in the browser's local time (empty on the server).
pub fn fmt_local(ms: i64) -> String {
    #[cfg(feature = "hydrate")]
    {
        let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64));
        format!(
            "{:02}.{:02}.{} {:02}:{:02}",
            d.get_date(),
            d.get_month() + 1,
            d.get_full_year(),
            d.get_hours(),
            d.get_minutes()
        )
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = ms;
        String::new()
    }
}
