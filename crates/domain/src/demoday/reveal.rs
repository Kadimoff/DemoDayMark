//! Results reveal, ported from DemoDayMark `shared/reveal.ts`: the order of
//! steps and what the public screen may see at each step. Unrevealed teams
//! never appear in the public view.

use serde::{Deserialize, Serialize};

pub const SPECIAL_RANKS: i64 = 3;
pub const MAX_TOP: i64 = 10;
pub const MAX_BATCH: i64 = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevealEntry {
    pub team_id: i64,
    pub name: String,
    #[serde(default)]
    pub project: String,
    pub rank: i64,
    pub score: f64,
    pub demo: f64,
    pub entry: Option<f64>,
    pub n: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevealSnapshot {
    pub created_at: i64,
    /// Best first; only teams that have a score.
    pub entries: Vec<RevealEntry>,
    pub max_total: f64,
    pub top: i64,
    pub batch: i64,
    pub manual: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    Suspense,
    Reveal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevealStep {
    pub kind: StepKind,
    pub index: usize,
    pub indices: Vec<usize>,
}

pub fn clamp_top(v: i64) -> i64 {
    v.clamp(0, MAX_TOP)
}
pub fn clamp_batch(v: i64) -> i64 {
    v.clamp(1, MAX_BATCH)
}

/// One coordinator click per step; the top places take two (place number first, then the team).
pub fn steps(entries: &[RevealEntry], top: i64, batch: i64) -> Vec<RevealStep> {
    let mut out = Vec::new();
    let mut group: Vec<usize> = Vec::new();
    fn flush(out: &mut Vec<RevealStep>, group: &mut Vec<usize>) {
        if let Some(&last) = group.last() {
            out.push(RevealStep {
                kind: StepKind::Reveal,
                index: last,
                indices: std::mem::take(group),
            });
        }
    }
    for i in (0..entries.len()).rev() {
        if entries[i].rank <= top {
            flush(&mut out, &mut group);
            out.push(RevealStep {
                kind: StepKind::Suspense,
                index: i,
                indices: vec![i],
            });
            out.push(RevealStep {
                kind: StepKind::Reveal,
                index: i,
                indices: vec![i],
            });
            continue;
        }
        group.push(i);
        if group.len() as i64 >= batch {
            flush(&mut out, &mut group);
        }
    }
    flush(&mut out, &mut group);
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevealedEntry {
    pub index: usize,
    pub team_id: i64,
    pub name: String,
    pub project: String,
    pub rank: i64,
    pub n: i64,
    pub score: Option<f64>,
    pub demo: Option<f64>,
    pub entry: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suspense {
    pub index: usize,
    pub rank: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RevealPublic {
    pub enabled: bool,
    pub event_name: String,
    pub total: usize,
    pub max_total: f64,
    pub step: usize,
    pub steps_total: usize,
    pub revealed: Vec<RevealedEntry>,
    pub suspense: Option<Suspense>,
    pub last: Option<RevealStep>,
    pub done: bool,
    pub hide_scores: bool,
    pub top: i64,
    pub manual: bool,
}

pub fn public_view(
    snapshot: Option<&RevealSnapshot>,
    step: usize,
    enabled: bool,
    event_name: &str,
    hide_scores: bool,
) -> RevealPublic {
    let Some(snap) = snapshot.filter(|_| enabled) else {
        return RevealPublic {
            event_name: event_name.into(),
            hide_scores,
            ..Default::default()
        };
    };
    let st = steps(&snap.entries, snap.top, snap.batch);
    let s = step.min(st.len());
    let done = &st[..s];
    let revealed = done
        .iter()
        .filter(|x| x.kind == StepKind::Reveal)
        .flat_map(|x| x.indices.iter().copied())
        .map(|i| {
            let e = &snap.entries[i];
            RevealedEntry {
                index: i,
                team_id: e.team_id,
                name: e.name.clone(),
                project: e.project.clone(),
                rank: e.rank,
                n: e.n,
                score: (!hide_scores).then_some(e.score),
                demo: (!hide_scores).then_some(e.demo),
                entry: if hide_scores { None } else { e.entry },
            }
        })
        .collect();
    let last = done.last().cloned();
    RevealPublic {
        enabled: true,
        event_name: event_name.into(),
        total: snap.entries.len(),
        max_total: if hide_scores { 0.0 } else { snap.max_total },
        step: s,
        steps_total: st.len(),
        revealed,
        suspense: last
            .as_ref()
            .filter(|l| l.kind == StepKind::Suspense)
            .map(|l| Suspense {
                index: l.index,
                rank: snap.entries[l.index].rank,
            }),
        last,
        done: s == st.len() && !st.is_empty(),
        hide_scores,
        top: snap.top,
        manual: snap.manual,
    }
}

/// The jurors' final decision (coordinator's order) replaces the score order; rank = position.
pub fn apply_final_order(
    entries: Vec<RevealEntry>,
    order: Option<&[i64]>,
) -> (Vec<RevealEntry>, bool) {
    let Some(order) = order.filter(|o| !o.is_empty()) else {
        return (entries, false);
    };
    let pos = |e: &RevealEntry| -> f64 {
        order
            .iter()
            .position(|id| *id == e.team_id)
            .map(|p| p as f64)
            .unwrap_or(1e6 + e.rank as f64)
    };
    let mut sorted = entries.clone();
    sorted.sort_by(|a, b| {
        pos(a)
            .partial_cmp(&pos(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let changed = sorted
        .iter()
        .zip(entries.iter())
        .any(|(a, b)| a.team_id != b.team_id);
    let out = sorted
        .into_iter()
        .enumerate()
        .map(|(i, mut e)| {
            e.rank = i as i64 + 1;
            e
        })
        .collect();
    (out, changed)
}

/// "1-ci", "3-cü", "6-cı", "10-cu": Azerbaijani ordinal suffix.
pub fn ordinal(n: i64) -> String {
    let d = (n % 10) as usize;
    let t = ((n / 10) % 10) as usize;
    const BY_DIGIT: [&str; 10] = ["", "ci", "ci", "cü", "cü", "ci", "cı", "ci", "ci", "cu"];
    const BY_TENS: [&str; 10] = ["cü", "cu", "ci", "cu", "cı", "ci", "cı", "ci", "ci", "cı"];
    format!("{n}-{}", if d > 0 { BY_DIGIT[d] } else { BY_TENS[t] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(ranks: &[i64]) -> Vec<RevealEntry> {
        ranks
            .iter()
            .enumerate()
            .map(|(i, r)| RevealEntry {
                team_id: i as i64 + 1,
                name: format!("T{}", i + 1),
                project: String::new(),
                rank: *r,
                score: 90.0 - i as f64,
                demo: 40.0,
                entry: Some(50.0),
                n: 3,
            })
            .collect()
    }

    #[test]
    fn top_three_take_two_steps() {
        let e = entries(&[1, 2, 3, 4, 5]);
        let s = steps(&e, 3, 1);
        let kinds: Vec<_> = s.iter().map(|x| (x.kind, x.index)).collect();
        assert_eq!(
            kinds,
            vec![
                (StepKind::Reveal, 4),
                (StepKind::Reveal, 3),
                (StepKind::Suspense, 2),
                (StepKind::Reveal, 2),
                (StepKind::Suspense, 1),
                (StepKind::Reveal, 1),
                (StepKind::Suspense, 0),
                (StepKind::Reveal, 0),
            ]
        );
    }

    #[test]
    fn batches_lower_places() {
        let e = entries(&[1, 2, 3, 4, 5, 6, 7]);
        let s = steps(&e, 1, 3);
        assert_eq!(s[0].indices, vec![6, 5, 4]);
        assert_eq!(s[1].indices, vec![3, 2, 1]);
        assert_eq!(s[2].kind, StepKind::Suspense);
    }

    #[test]
    fn public_view_never_leaks_unrevealed() {
        let e = entries(&[1, 2, 3, 4]);
        let snap = RevealSnapshot {
            created_at: 0,
            entries: e,
            max_total: 100.0,
            top: 3,
            batch: 1,
            manual: false,
        };
        let off = public_view(Some(&snap), 3, false, "X", false);
        assert!(!off.enabled && off.revealed.is_empty() && off.total == 0);
        let p = public_view(Some(&snap), 2, true, "X", false);
        assert_eq!(p.revealed.len(), 1);
        assert_eq!(p.revealed[0].rank, 4);
        assert_eq!(p.suspense, Some(Suspense { index: 2, rank: 3 }));
        let h = public_view(Some(&snap), 1, true, "X", true);
        assert_eq!(h.revealed[0].score, None);
        assert_eq!(h.max_total, 0.0);
        let all = public_view(Some(&snap), 99, true, "X", false);
        assert!(all.done);
        assert_eq!(all.revealed.len(), 4);
    }

    #[test]
    fn final_order_overrides() {
        let e = entries(&[1, 2, 3]);
        let (out, manual) = apply_final_order(e.clone(), Some(&[3, 1]));
        let ids: Vec<_> = out.iter().map(|x| (x.team_id, x.rank)).collect();
        assert_eq!(ids, vec![(3, 1), (1, 2), (2, 3)]);
        assert!(manual);
        let (same, m) = apply_final_order(e, None);
        assert_eq!(same.len(), 3);
        assert!(!m);
    }

    #[test]
    fn ordinals() {
        assert_eq!(ordinal(1), "1-ci");
        assert_eq!(ordinal(3), "3-cü");
        assert_eq!(ordinal(6), "6-cı");
        assert_eq!(ordinal(10), "10-cu");
        assert_eq!(ordinal(20), "20-ci");
        assert_eq!(clamp_top(99), 10);
        assert_eq!(clamp_batch(0), 1);
    }
}
