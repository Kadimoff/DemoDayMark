//! Shared pitch timer, ported from DemoDayMark `shared/timer.ts`.
//!
//! One continuous timeline: `[0, pitch)` is the pitch, `[pitch, pitch + qa)` is
//! Q&A, after that "done". `position = offset + (running ? (now - anchor) / 1000 : 0)`.
//! The server stores the state; every screen computes the clock from `serverNow`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TimerState {
    pub visible: bool,
    pub running: bool,
    pub offset_sec: f64,
    /// Server time (ms) when the timer was last (re)started.
    pub anchor_at: Option<i64>,
    pub pitch_sec: i64,
    pub qa_sec: i64,
}

impl Default for TimerState {
    fn default() -> Self {
        TimerState {
            visible: false,
            running: false,
            offset_sec: 0.0,
            anchor_at: None,
            pitch_sec: 180,
            qa_sec: 120,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    Pitch,
    Qa,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TimerView {
    pub kind: Phase,
    pub running: bool,
    /// Whole seconds left in the current phase (ceil).
    pub remaining: i64,
    pub remaining_exact: f64,
    pub phase_total: i64,
    pub position: f64,
    /// At the very start of the pitch, not started.
    pub ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerAction {
    Pitch,
    Qa,
    Toggle,
    Pause,
    Resume,
    Reset,
    Stop,
}

impl TimerAction {
    pub fn parse(s: &str) -> Option<TimerAction> {
        Some(match s {
            "pitch" => TimerAction::Pitch,
            "qa" => TimerAction::Qa,
            "toggle" => TimerAction::Toggle,
            "pause" => TimerAction::Pause,
            "resume" => TimerAction::Resume,
            "reset" => TimerAction::Reset,
            "stop" => TimerAction::Stop,
            _ => return None,
        })
    }
}

pub fn position(t: &TimerState, now: i64) -> f64 {
    let live = match (t.running, t.anchor_at) {
        (true, Some(a)) => (now - a) as f64 / 1000.0,
        _ => 0.0,
    };
    (t.offset_sec + live).max(0.0)
}

pub fn view(t: &TimerState, now: i64) -> TimerView {
    let pos = position(t, now);
    let pitch = t.pitch_sec as f64;
    let end = (t.pitch_sec + t.qa_sec) as f64;
    if !t.visible {
        return TimerView {
            kind: Phase::Idle,
            running: false,
            remaining: t.pitch_sec,
            remaining_exact: pitch,
            phase_total: t.pitch_sec,
            position: 0.0,
            ready: false,
        };
    }
    let (kind, left, total) = if pos < pitch {
        (Phase::Pitch, pitch - pos, t.pitch_sec)
    } else if pos < end {
        (Phase::Qa, end - pos, t.qa_sec)
    } else {
        (Phase::Done, 0.0, t.qa_sec)
    };
    TimerView {
        kind,
        running: t.running && kind != Phase::Done,
        remaining: ((left - 1e-6).ceil() as i64).max(0),
        remaining_exact: left.max(0.0),
        phase_total: total,
        position: pos,
        ready: !t.running && pos == 0.0,
    }
}

pub fn fmt_clock(sec: i64) -> String {
    let s = sec.max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

/// Applies a coordinator action; returns the new state.
pub fn apply(t: &TimerState, action: TimerAction, now: i64) -> TimerState {
    let end = (t.pitch_sec + t.qa_sec) as f64;
    let pos = position(t, now).min(end);
    match action {
        TimerAction::Pitch => TimerState {
            visible: true,
            running: true,
            offset_sec: 0.0,
            anchor_at: Some(now),
            ..*t
        },
        TimerAction::Qa => TimerState {
            visible: true,
            running: true,
            offset_sec: t.pitch_sec as f64,
            anchor_at: Some(now),
            ..*t
        },
        TimerAction::Pause => TimerState {
            running: false,
            offset_sec: pos,
            anchor_at: None,
            ..*t
        },
        TimerAction::Resume => TimerState {
            visible: true,
            running: true,
            offset_sec: if pos >= end { 0.0 } else { pos },
            anchor_at: Some(now),
            ..*t
        },
        TimerAction::Toggle => {
            let a = if t.running && pos < end {
                TimerAction::Pause
            } else {
                TimerAction::Resume
            };
            apply(t, a, now)
        }
        TimerAction::Reset => TimerState {
            visible: true,
            running: false,
            offset_sec: 0.0,
            anchor_at: None,
            ..*t
        },
        TimerAction::Stop => TimerState {
            visible: false,
            running: false,
            offset_sec: 0.0,
            anchor_at: None,
            ..*t
        },
    }
}

/// Manual correction: `add_sec > 0` gives more time, `< 0` takes some away
/// (within the current phase); running/paused state is kept.
pub fn adjust(
    t: &TimerState,
    now: i64,
    add_sec: Option<f64>,
    set_remaining: Option<f64>,
) -> TimerState {
    if !t.visible {
        return *t;
    }
    let pitch = t.pitch_sec as f64;
    let end = (t.pitch_sec + t.qa_sec) as f64;
    let pos = position(t, now).min(end);
    let mut next = pos;
    if let Some(add) = add_sec {
        let (start, stop) = if pos < pitch {
            (0.0, pitch)
        } else {
            (pitch, end)
        };
        next = start.max(stop.min(pos - add));
        if pos >= end && add > 0.0 {
            next = pitch.max(end - add);
        }
    } else if let Some(rem) = set_remaining {
        let (phase_start, phase_end) = if pos < pitch {
            (0.0, pitch)
        } else {
            (pitch, end)
        };
        next = phase_start.max(phase_end.min(phase_end - rem));
    }
    TimerState {
        offset_sec: next,
        anchor_at: if t.running { Some(now) } else { None },
        ..*t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T0: i64 = 1_000_000;

    #[test]
    fn pitch_then_qa_then_done() {
        let t = apply(&TimerState::default(), TimerAction::Pitch, T0);
        assert_eq!(view(&t, T0).kind, Phase::Pitch);
        assert_eq!(view(&t, T0 + 1000).remaining, 179);
        let v = view(&t, T0 + 181_000);
        assert_eq!((v.kind, v.remaining), (Phase::Qa, 119));
        let v = view(&t, T0 + 301_000);
        assert_eq!((v.kind, v.remaining, v.running), (Phase::Done, 0, false));
    }

    #[test]
    fn pause_resume_keeps_time() {
        let mut t = apply(&TimerState::default(), TimerAction::Pitch, T0);
        t = apply(&t, TimerAction::Pause, T0 + 30_000);
        assert_eq!(view(&t, T0 + 999_000).remaining, 150);
        t = apply(&t, TimerAction::Resume, T0 + 999_000);
        assert_eq!(view(&t, T0 + 1_009_000).remaining, 140);
    }

    #[test]
    fn qa_and_stop() {
        let t = apply(&TimerState::default(), TimerAction::Qa, T0);
        let v = view(&t, T0);
        assert_eq!((v.kind, v.remaining), (Phase::Qa, 120));
        assert_eq!(
            view(&apply(&t, TimerAction::Stop, T0), T0).kind,
            Phase::Idle
        );
    }

    #[test]
    fn adjust_within_phase() {
        let t = apply(&TimerState::default(), TimerAction::Pitch, T0);
        // +30 s at 10 s in: 170 + 30 capped at the pitch start (180 left)
        let a = adjust(&t, T0 + 10_000, Some(30.0), None);
        assert_eq!(view(&a, T0 + 10_000).remaining, 180);
        // -30 s at 10 s in: 140 left
        let b = adjust(&t, T0 + 10_000, Some(-30.0), None);
        assert_eq!(view(&b, T0 + 10_000).remaining, 140);
        // taking more than is left ends the pitch: Q&A starts in full
        let c = adjust(&t, T0 + 170_000, Some(-30.0), None);
        let v = view(&c, T0 + 170_000);
        assert_eq!((v.kind, v.remaining), (Phase::Qa, 120));
        // after done, +30 reopens Q&A with 30 s
        let d = adjust(&t, T0 + 400_000, Some(30.0), None);
        let v = view(&d, T0 + 400_000);
        assert_eq!((v.kind, v.remaining), (Phase::Qa, 30));
        let e = adjust(&t, T0, None, Some(60.0));
        assert_eq!(view(&e, T0).remaining, 60);
    }

    #[test]
    fn toggle_and_clock() {
        let t = apply(&TimerState::default(), TimerAction::Toggle, T0);
        assert!(t.running);
        let p = apply(&t, TimerAction::Toggle, T0 + 5000);
        assert!(!p.running);
        assert_eq!(fmt_clock(180), "3:00");
        assert_eq!(fmt_clock(65), "1:05");
        assert_eq!(TimerAction::parse("qa"), Some(TimerAction::Qa));
        assert_eq!(TimerAction::parse("x"), None);
    }
}
