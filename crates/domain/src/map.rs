//! Knowledge map logic: module states for one learner, prerequisite graph
//! checks and module completion rules.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// What a learner sees on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum ModuleState {
    /// All prerequisites done; not started.
    Open,
    /// Started (items marked) but not completed.
    InProgress,
    /// Practical handed in, waiting for a mentor to verify.
    Pending,
    Done,
    /// At least one prerequisite is not done.
    Locked,
}

impl ModuleState {
    pub fn code(self) -> &'static str {
        match self {
            ModuleState::Open => "open",
            ModuleState::InProgress => "in_progress",
            ModuleState::Pending => "pending",
            ModuleState::Done => "done",
            ModuleState::Locked => "locked",
        }
    }
    pub fn is_accessible(self) -> bool {
        !matches!(self, ModuleState::Locked)
    }
}

/// Stored progress row of a learner for one module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    InProgress,
    Pending,
    Done,
}

/// Compute the state of every module. `prereqs` maps module -> its prerequisites.
pub fn module_states(
    modules: &[i64],
    prereqs: &[(i64, i64)],
    progress: &HashMap<i64, Stored>,
) -> HashMap<i64, ModuleState> {
    let mut req: HashMap<i64, Vec<i64>> = HashMap::new();
    for (m, p) in prereqs {
        req.entry(*m).or_default().push(*p);
    }
    modules
        .iter()
        .map(|m| {
            let st = match progress.get(m) {
                Some(Stored::Done) => ModuleState::Done,
                other => {
                    let unlocked = req
                        .get(m)
                        .map(|ps| ps.iter().all(|p| progress.get(p) == Some(&Stored::Done)))
                        .unwrap_or(true);
                    if !unlocked {
                        ModuleState::Locked
                    } else {
                        match other {
                            Some(Stored::InProgress) => ModuleState::InProgress,
                            Some(Stored::Pending) => ModuleState::Pending,
                            _ => ModuleState::Open,
                        }
                    }
                }
            };
            (*m, st)
        })
        .collect()
}

/// Would adding the edge `module requires prereq` create a cycle (or a self loop)?
pub fn would_create_cycle(prereqs: &[(i64, i64)], module: i64, prereq: i64) -> bool {
    if module == prereq {
        return true;
    }
    // A cycle appears if `module` is already reachable from `prereq` following
    // prerequisite edges (prereq requires ... requires module).
    let mut req: HashMap<i64, Vec<i64>> = HashMap::new();
    for (m, p) in prereqs {
        req.entry(*m).or_default().push(*p);
    }
    let mut stack = vec![prereq];
    let mut seen = HashSet::new();
    while let Some(n) = stack.pop() {
        if n == module {
            return true;
        }
        if seen.insert(n) {
            if let Some(ps) = req.get(&n) {
                stack.extend(ps.iter().copied());
            }
        }
    }
    false
}

/// How a module is checked before it counts as done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckKind {
    /// Done when every topic/material item is marked.
    None,
    /// Done when the quiz is passed (auto graded).
    Quiz,
    /// Practical work handed in, a mentor verifies it.
    Practical,
}

impl CheckKind {
    pub fn code(self) -> &'static str {
        match self {
            CheckKind::None => "none",
            CheckKind::Quiz => "quiz",
            CheckKind::Practical => "practical",
        }
    }
    pub fn from_code(s: &str) -> Self {
        match s {
            "quiz" => CheckKind::Quiz,
            "practical" => CheckKind::Practical,
            _ => CheckKind::None,
        }
    }
}

/// Minimal share of correct quiz answers to pass.
pub const QUIZ_PASS: f64 = 0.6;

/// Grade a multiple-choice quiz: `answers[i]` is the chosen option for
/// question `i`, `keys[i]` the correct option. Returns share correct.
pub fn grade_quiz(keys: &[usize], answers: &[Option<usize>]) -> f64 {
    if keys.is_empty() {
        return 1.0;
    }
    let correct = keys
        .iter()
        .enumerate()
        .filter(|(i, k)| answers.get(*i).copied().flatten() == Some(**k))
        .count();
    correct as f64 / keys.len() as f64
}

pub fn quiz_passed(score: f64) -> bool {
    score + 1e-9 >= QUIZ_PASS
}

/// Resulting stored state after the learner completes the check.
pub fn completion_after_check(
    check: CheckKind,
    all_items_marked: bool,
    quiz_score: Option<f64>,
    practical_submitted: bool,
) -> Option<Stored> {
    match check {
        CheckKind::None => all_items_marked.then_some(Stored::Done),
        CheckKind::Quiz => match quiz_score {
            Some(s) if quiz_passed(s) => Some(Stored::Done),
            _ => None,
        },
        CheckKind::Practical => practical_submitted.then_some(Stored::Pending),
    }
}

/// Topological layering (longest path from roots) for auto layout; modules in a
/// cycle (should not happen) get layer 0.
pub fn layers(modules: &[i64], prereqs: &[(i64, i64)]) -> HashMap<i64, usize> {
    let mut memo: HashMap<i64, usize> = HashMap::new();
    let mut req: HashMap<i64, Vec<i64>> = HashMap::new();
    for (m, p) in prereqs {
        req.entry(*m).or_default().push(*p);
    }
    fn depth(
        n: i64,
        req: &HashMap<i64, Vec<i64>>,
        memo: &mut HashMap<i64, usize>,
        path: &mut HashSet<i64>,
    ) -> usize {
        if let Some(d) = memo.get(&n) {
            return *d;
        }
        if !path.insert(n) {
            return 0;
        }
        let d = req
            .get(&n)
            .map(|ps| {
                ps.iter()
                    .map(|p| depth(*p, req, memo, path) + 1)
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        path.remove(&n);
        memo.insert(n, d);
        d
    }
    for m in modules {
        let mut path = HashSet::new();
        depth(*m, &req, &mut memo, &mut path);
    }
    memo
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prog(v: &[(i64, Stored)]) -> HashMap<i64, Stored> {
        v.iter().copied().collect()
    }

    #[test]
    fn roots_are_open_children_locked() {
        let s = module_states(&[1, 2, 3], &[(2, 1), (3, 2)], &HashMap::new());
        assert_eq!(s[&1], ModuleState::Open);
        assert_eq!(s[&2], ModuleState::Locked);
        assert_eq!(s[&3], ModuleState::Locked);
    }

    #[test]
    fn done_unlocks_next() {
        let s = module_states(&[1, 2, 3], &[(2, 1), (3, 2)], &prog(&[(1, Stored::Done)]));
        assert_eq!(s[&1], ModuleState::Done);
        assert_eq!(s[&2], ModuleState::Open);
        assert_eq!(s[&3], ModuleState::Locked);
    }

    #[test]
    fn all_prereqs_needed() {
        let p = [(3, 1), (3, 2)];
        let s = module_states(&[1, 2, 3], &p, &prog(&[(1, Stored::Done)]));
        assert_eq!(s[&3], ModuleState::Locked);
        let s = module_states(
            &[1, 2, 3],
            &p,
            &prog(&[(1, Stored::Done), (2, Stored::Pending)]),
        );
        assert_eq!(s[&2], ModuleState::Pending);
        assert_eq!(s[&3], ModuleState::Locked, "pending is not done");
        let s = module_states(
            &[1, 2, 3],
            &p,
            &prog(&[(1, Stored::Done), (2, Stored::Done)]),
        );
        assert_eq!(s[&3], ModuleState::Open);
    }

    #[test]
    fn in_progress_kept_and_done_stays_done_even_if_prereq_reset() {
        let s = module_states(&[1, 2], &[(2, 1)], &prog(&[(1, Stored::InProgress)]));
        assert_eq!(s[&1], ModuleState::InProgress);
        let s = module_states(&[1, 2], &[(2, 1)], &prog(&[(2, Stored::Done)]));
        assert_eq!(s[&2], ModuleState::Done);
        assert!(!ModuleState::Locked.is_accessible());
        assert!(ModuleState::Open.is_accessible());
    }

    #[test]
    fn cycles_detected() {
        let p = [(2, 1), (3, 2)];
        assert!(would_create_cycle(&p, 1, 3));
        assert!(would_create_cycle(&p, 1, 1));
        assert!(!would_create_cycle(&p, 3, 1));
        assert!(!would_create_cycle(&p, 4, 3));
    }

    #[test]
    fn quiz_grading() {
        assert_eq!(grade_quiz(&[0, 1, 2], &[Some(0), Some(1), Some(2)]), 1.0);
        assert!((grade_quiz(&[0, 1, 2], &[Some(0), None, Some(1)]) - 1.0 / 3.0).abs() < 1e-9);
        assert_eq!(grade_quiz(&[0, 1], &[Some(0)]), 0.5);
        assert_eq!(grade_quiz(&[], &[]), 1.0);
        assert!(quiz_passed(0.6));
        assert!(!quiz_passed(0.59));
    }

    #[test]
    fn completion_rules() {
        assert_eq!(
            completion_after_check(CheckKind::None, true, None, false),
            Some(Stored::Done)
        );
        assert_eq!(
            completion_after_check(CheckKind::None, false, None, false),
            None
        );
        assert_eq!(
            completion_after_check(CheckKind::Quiz, true, Some(0.5), false),
            None
        );
        assert_eq!(
            completion_after_check(CheckKind::Quiz, false, Some(0.8), false),
            Some(Stored::Done)
        );
        assert_eq!(
            completion_after_check(CheckKind::Practical, true, None, true),
            Some(Stored::Pending)
        );
        assert_eq!(
            completion_after_check(CheckKind::Practical, true, None, false),
            None
        );
        assert_eq!(CheckKind::from_code("quiz"), CheckKind::Quiz);
        assert_eq!(CheckKind::from_code("???"), CheckKind::None);
    }

    #[test]
    fn layering() {
        let l = layers(&[1, 2, 3, 4], &[(2, 1), (3, 2), (3, 1), (4, 1)]);
        assert_eq!(l[&1], 0);
        assert_eq!(l[&2], 1);
        assert_eq!(l[&3], 2);
        assert_eq!(l[&4], 1);
    }
}
