//! Ranking formula. Every component is a share in `0..=1`; the score is
//! `100 * sum(weight_i * component_i)` with the programme weights normalised to
//! sum 1. The breakdown keeps each part so the UI can show where points come from.
//!
//! * `module_xp`: XP earned / XP available on the map.
//! * `task_quality`: weighted mean of rubric aggregates of reviewed tasks; a task
//!   that is past due with nothing handed in counts as 0.
//! * `on_time`: share of due or handed-in tasks that were handed in on time.
//! * `demoday`: DemoDay jury score (F2; weight 0 by default).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Weights {
    pub module_xp: f64,
    pub task_quality: f64,
    pub on_time: f64,
    #[serde(default)]
    pub demoday: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Weights {
            module_xp: 0.4,
            task_quality: 0.45,
            on_time: 0.15,
            demoday: 0.0,
        }
    }
}

impl Weights {
    /// Negative values become 0; all-zero falls back to the default.
    pub fn normalized(self) -> Weights {
        let c = |v: f64| if v.is_finite() && v > 0.0 { v } else { 0.0 };
        let w = Weights {
            module_xp: c(self.module_xp),
            task_quality: c(self.task_quality),
            on_time: c(self.on_time),
            demoday: c(self.demoday),
        };
        let sum = w.module_xp + w.task_quality + w.on_time + w.demoday;
        if sum <= 0.0 {
            return Weights::default().normalized();
        }
        Weights {
            module_xp: w.module_xp / sum,
            task_quality: w.task_quality / sum,
            on_time: w.on_time / sum,
            demoday: w.demoday / sum,
        }
    }
}

/// One task as seen by the person or team being ranked.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TaskOutcome {
    pub weight: f64,
    /// Rubric aggregate (0..=1) of the latest review, if any.
    pub quality: Option<f64>,
    pub due_at: Option<i64>,
    /// First hand-in time (unix seconds).
    pub submitted_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Input {
    pub xp_earned: i64,
    pub xp_total: i64,
    pub tasks: Vec<TaskOutcome>,
    pub demoday: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Breakdown {
    pub xp_earned: i64,
    pub xp_ratio: f64,
    pub quality: f64,
    /// Tasks counted for quality.
    pub quality_n: usize,
    pub on_time: f64,
    pub on_time_hits: usize,
    /// Tasks counted for punctuality.
    pub on_time_n: usize,
    pub demoday: f64,
    pub xp_pts: f64,
    pub quality_pts: f64,
    pub on_time_pts: f64,
    pub demoday_pts: f64,
    pub score: f64,
}

fn clamp01(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn score(input: &Input, weights: Weights, now: i64) -> Breakdown {
    let w = weights.normalized();
    let xp_ratio = if input.xp_total > 0 {
        clamp01(input.xp_earned as f64 / input.xp_total as f64)
    } else {
        0.0
    };

    let mut q_num = 0.0;
    let mut q_den = 0.0;
    let mut quality_n = 0;
    let mut hits = 0;
    let mut on_time_n = 0;
    for t in &input.tasks {
        let tw = if t.weight.is_finite() && t.weight > 0.0 {
            t.weight
        } else {
            0.0
        };
        let overdue_missing = t.submitted_at.is_none() && matches!(t.due_at, Some(d) if now > d);
        if let Some(q) = t.quality {
            q_num += tw * clamp01(q);
            q_den += tw;
            quality_n += 1;
        } else if overdue_missing {
            q_den += tw;
            quality_n += 1;
        }
        match t.submitted_at {
            Some(s) => {
                on_time_n += 1;
                if !matches!(t.due_at, Some(d) if s > d) {
                    hits += 1;
                }
            }
            None if overdue_missing => on_time_n += 1,
            None => {}
        }
    }
    let quality = if q_den > 0.0 { q_num / q_den } else { 0.0 };
    let on_time = if on_time_n > 0 {
        hits as f64 / on_time_n as f64
    } else {
        0.0
    };
    let demoday = clamp01(input.demoday.unwrap_or(0.0));

    let xp_pts = 100.0 * w.module_xp * xp_ratio;
    let quality_pts = 100.0 * w.task_quality * quality;
    let on_time_pts = 100.0 * w.on_time * on_time;
    let demoday_pts = 100.0 * w.demoday * demoday;
    Breakdown {
        xp_earned: input.xp_earned,
        xp_ratio,
        quality,
        quality_n,
        on_time,
        on_time_hits: hits,
        on_time_n,
        demoday,
        xp_pts,
        quality_pts,
        on_time_pts,
        demoday_pts,
        score: xp_pts + quality_pts + on_time_pts + demoday_pts,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry<K> {
    pub key: K,
    pub name: String,
    pub breakdown: Breakdown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ranked<K> {
    pub place: usize,
    pub key: K,
    pub name: String,
    pub breakdown: Breakdown,
}

/// Round to 2 decimals: scores equal at this precision share a place.
pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Sort by score (desc), then XP (desc), then name; equal rounded scores and
/// XP share a place (1, 1, 3).
pub fn rank<K: Clone>(mut entries: Vec<Entry<K>>) -> Vec<Ranked<K>> {
    entries.sort_by(|a, b| {
        round2(b.breakdown.score)
            .partial_cmp(&round2(a.breakdown.score))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.breakdown.xp_earned.cmp(&a.breakdown.xp_earned))
            .then(a.name.cmp(&b.name))
    });
    let mut out: Vec<Ranked<K>> = Vec::with_capacity(entries.len());
    for (i, e) in entries.into_iter().enumerate() {
        let place = match out.last() {
            Some(prev)
                if round2(prev.breakdown.score) == round2(e.breakdown.score)
                    && prev.breakdown.xp_earned == e.breakdown.xp_earned =>
            {
                prev.place
            }
            _ => i + 1,
        };
        out.push(Ranked {
            place,
            key: e.key,
            name: e.name,
            breakdown: e.breakdown,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000;

    fn t(weight: f64, quality: Option<f64>, due: Option<i64>, sub: Option<i64>) -> TaskOutcome {
        TaskOutcome {
            weight,
            quality,
            due_at: due,
            submitted_at: sub,
        }
    }

    #[test]
    fn weights_normalize() {
        let w = Weights {
            module_xp: 2.0,
            task_quality: 2.0,
            on_time: 0.0,
            demoday: 0.0,
        }
        .normalized();
        assert!((w.module_xp - 0.5).abs() < 1e-9);
        assert!((w.task_quality - 0.5).abs() < 1e-9);
        let w = Weights {
            module_xp: -1.0,
            task_quality: 0.0,
            on_time: 0.0,
            demoday: f64::NAN,
        }
        .normalized();
        assert_eq!(w, Weights::default().normalized());
        let d = Weights::default().normalized();
        assert!((d.module_xp + d.task_quality + d.on_time + d.demoday - 1.0).abs() < 1e-9);
    }

    #[test]
    fn perfect_participant_scores_100() {
        let i = Input {
            xp_earned: 500,
            xp_total: 500,
            tasks: vec![t(1.0, Some(1.0), Some(500), Some(400))],
            demoday: None,
        };
        let b = score(&i, Weights::default(), NOW);
        assert!((b.score - 100.0).abs() < 1e-9, "{b:?}");
        assert_eq!(b.on_time_hits, 1);
    }

    #[test]
    fn empty_participant_scores_0() {
        let b = score(&Input::default(), Weights::default(), NOW);
        assert_eq!(b.score, 0.0);
        assert_eq!(b.quality_n, 0);
        assert_eq!(b.on_time_n, 0);
    }

    #[test]
    fn breakdown_parts_sum_to_score() {
        let i = Input {
            xp_earned: 120,
            xp_total: 400,
            tasks: vec![
                t(2.0, Some(0.8), Some(500), Some(400)),
                t(1.0, Some(0.5), Some(500), Some(600)),
                t(1.0, None, Some(900), Some(800)), // handed in, not reviewed
                t(1.0, None, Some(2000), None),     // not due yet: ignored
            ],
            demoday: None,
        };
        let b = score(&i, Weights::default(), NOW);
        assert!((b.xp_ratio - 0.3).abs() < 1e-9);
        assert!((b.quality - (2.0 * 0.8 + 0.5) / 3.0).abs() < 1e-9);
        assert_eq!(b.quality_n, 2);
        assert_eq!((b.on_time_hits, b.on_time_n), (2, 3));
        let sum = b.xp_pts + b.quality_pts + b.on_time_pts + b.demoday_pts;
        assert!((sum - b.score).abs() < 1e-9);
        assert!((b.xp_pts - 12.0).abs() < 1e-9);
    }

    #[test]
    fn overdue_missing_counts_as_zero_and_late() {
        let i = Input {
            xp_earned: 0,
            xp_total: 100,
            tasks: vec![
                t(1.0, Some(1.0), Some(10), Some(5)),
                t(1.0, None, Some(10), None),
            ],
            demoday: None,
        };
        let b = score(&i, Weights::default(), NOW);
        assert!((b.quality - 0.5).abs() < 1e-9);
        assert!((b.on_time - 0.5).abs() < 1e-9);
    }

    #[test]
    fn task_without_due_is_on_time() {
        let i = Input {
            tasks: vec![t(1.0, None, None, Some(5_000))],
            ..Default::default()
        };
        let b = score(&i, Weights::default(), NOW);
        assert_eq!((b.on_time_hits, b.on_time_n), (1, 1));
    }

    #[test]
    fn demoday_weight_applies() {
        let w = Weights {
            module_xp: 0.0,
            task_quality: 0.0,
            on_time: 0.0,
            demoday: 1.0,
        };
        let i = Input {
            demoday: Some(0.75),
            ..Default::default()
        };
        assert!((score(&i, w, NOW).score - 75.0).abs() < 1e-9);
    }

    #[test]
    fn ranking_order_and_ties() {
        let mk = |name: &str, s: f64, xp: i64| Entry {
            key: name.to_string(),
            name: name.to_string(),
            breakdown: Breakdown {
                score: s,
                xp_earned: xp,
                ..Default::default()
            },
        };
        let r = rank(vec![
            mk("Cavid", 50.0, 100),
            mk("Aysel", 70.004, 10),
            mk("Bəhruz", 70.0, 10),
            mk("Dəniz", 50.0, 200),
            mk("Elvin", 10.0, 0),
        ]);
        let names: Vec<_> = r.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Aysel", "Bəhruz", "Dəniz", "Cavid", "Elvin"]);
        let places: Vec<_> = r.iter().map(|x| x.place).collect();
        assert_eq!(places, [1, 1, 3, 4, 5]);
    }
}
