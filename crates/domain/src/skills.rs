//! Skill profile: each completed module gives `xp * weight` to its skills and
//! each reviewed task gives `task_points * quality * weight`. The profile value
//! of a skill is the share of the maximum reachable in the programme (0..=100).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Points a task of weight 1.0 is worth for skills (comparable to a module XP).
pub const TASK_SKILL_POINTS: f64 = 100.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Contribution {
    pub skill_id: i64,
    /// Maximum points this source can give the skill.
    pub max: f64,
    /// Points actually earned (0..=max).
    pub earned: f64,
}

/// Contributions of a module: earned only if done.
pub fn module_contrib(xp: i64, weights: &[(i64, f64)], done: bool) -> Vec<Contribution> {
    weights
        .iter()
        .filter(|(_, w)| *w > 0.0)
        .map(|(s, w)| {
            let max = xp.max(0) as f64 * w;
            Contribution {
                skill_id: *s,
                max,
                earned: if done { max } else { 0.0 },
            }
        })
        .collect()
}

/// Contributions of a task: earned in proportion to the review quality.
pub fn task_contrib(
    task_weight: f64,
    weights: &[(i64, f64)],
    quality: Option<f64>,
) -> Vec<Contribution> {
    let tw = if task_weight > 0.0 { task_weight } else { 0.0 };
    weights
        .iter()
        .filter(|(_, w)| *w > 0.0)
        .map(|(s, w)| {
            let max = TASK_SKILL_POINTS * tw * w;
            let q = quality.unwrap_or(0.0).clamp(0.0, 1.0);
            Contribution {
                skill_id: *s,
                max,
                earned: max * q,
            }
        })
        .collect()
}

/// Sum contributions per skill and return `skill -> 0..=100`.
/// Skills without any possible points are reported as 0.
pub fn profile(skills: &[i64], contribs: &[Contribution]) -> BTreeMap<i64, f64> {
    let mut max: BTreeMap<i64, f64> = skills.iter().map(|s| (*s, 0.0)).collect();
    let mut got: BTreeMap<i64, f64> = skills.iter().map(|s| (*s, 0.0)).collect();
    for c in contribs {
        if let Some(m) = max.get_mut(&c.skill_id) {
            *m += c.max;
            *got.get_mut(&c.skill_id).unwrap() += c.earned.min(c.max);
        }
    }
    skills
        .iter()
        .map(|s| {
            let m = max[s];
            (
                *s,
                if m > 0.0 {
                    (100.0 * got[s] / m).clamp(0.0, 100.0)
                } else {
                    0.0
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_points_only_when_done() {
        let c = module_contrib(100, &[(1, 1.0), (2, 0.5), (3, 0.0)], false);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].earned, 0.0);
        assert_eq!(c[1].max, 50.0);
        let c = module_contrib(100, &[(1, 1.0)], true);
        assert_eq!(c[0].earned, 100.0);
    }

    #[test]
    fn task_points_scale_with_quality() {
        let c = task_contrib(2.0, &[(1, 0.5)], Some(0.8));
        assert_eq!(c[0].max, 100.0);
        assert!((c[0].earned - 80.0).abs() < 1e-9);
        let c = task_contrib(1.0, &[(1, 1.0)], None);
        assert_eq!(c[0].earned, 0.0);
    }

    #[test]
    fn profile_shares() {
        let mut cs = module_contrib(100, &[(1, 1.0)], true);
        cs.extend(module_contrib(100, &[(1, 1.0), (2, 1.0)], false));
        cs.extend(task_contrib(1.0, &[(2, 1.0)], Some(0.5)));
        let p = profile(&[1, 2, 3], &cs);
        assert!((p[&1] - 50.0).abs() < 1e-9);
        assert!((p[&2] - 25.0).abs() < 1e-9);
        assert_eq!(p[&3], 0.0);
    }

    #[test]
    fn unknown_skills_ignored() {
        let cs = module_contrib(10, &[(9, 1.0)], true);
        let p = profile(&[1], &cs);
        assert_eq!(p.len(), 1);
        assert_eq!(p[&1], 0.0);
    }
}
