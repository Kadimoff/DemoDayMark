//! Milestone gates: a team may pass a gate when every required module is done
//! by all team members (or by at least one member, per gate rule) and every
//! required task is accepted. A coordinator then approves the gate.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GateState {
    /// Requirements are not met yet.
    Blocked,
    /// Requirements met, waiting for coordinator approval.
    Ready,
    Approved,
}

impl GateState {
    pub fn code(self) -> &'static str {
        match self {
            GateState::Blocked => "blocked",
            GateState::Ready => "ready",
            GateState::Approved => "approved",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct GateFacts {
    /// For every required module: how many team members finished it.
    pub module_done_counts: Vec<usize>,
    pub team_size: usize,
    /// For every required task: accepted for this team?
    pub tasks_accepted: Vec<bool>,
    pub approved: bool,
}

/// Required modules must be done by at least half of the team (rounded up,
/// minimum one member); required tasks must be accepted.
pub fn gate_state(f: &GateFacts) -> GateState {
    if f.approved {
        return GateState::Approved;
    }
    let need = f.team_size.div_ceil(2).max(1);
    let modules_ok = f.module_done_counts.iter().all(|c| *c >= need);
    let tasks_ok = f.tasks_accepted.iter().all(|a| *a);
    if modules_ok && tasks_ok {
        GateState::Ready
    } else {
        GateState::Blocked
    }
}

/// Share of requirements met (0..=1) for a progress bar.
pub fn gate_progress(f: &GateFacts) -> f64 {
    let need = f.team_size.div_ceil(2).max(1);
    let total = f.module_done_counts.len() + f.tasks_accepted.len();
    if total == 0 {
        return 1.0;
    }
    let met = f.module_done_counts.iter().filter(|c| **c >= need).count()
        + f.tasks_accepted.iter().filter(|a| **a).count();
    met as f64 / total as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_until_half_team_done() {
        let mut f = GateFacts {
            module_done_counts: vec![1],
            team_size: 4,
            ..Default::default()
        };
        assert_eq!(gate_state(&f), GateState::Blocked);
        assert_eq!(gate_progress(&f), 0.0);
        f.module_done_counts = vec![2];
        assert_eq!(gate_state(&f), GateState::Ready);
        assert_eq!(gate_progress(&f), 1.0);
    }

    #[test]
    fn tasks_must_be_accepted() {
        let f = GateFacts {
            module_done_counts: vec![3],
            team_size: 3,
            tasks_accepted: vec![true, false],
            approved: false,
        };
        assert_eq!(gate_state(&f), GateState::Blocked);
        assert!((gate_progress(&f) - 2.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn approved_wins_and_empty_gate_ready() {
        let f = GateFacts {
            approved: true,
            ..Default::default()
        };
        assert_eq!(gate_state(&f), GateState::Approved);
        let f = GateFacts::default();
        assert_eq!(gate_state(&f), GateState::Ready);
        assert_eq!(GateState::Ready.code(), "ready");
    }

    #[test]
    fn single_member_team_needs_one() {
        let f = GateFacts {
            module_done_counts: vec![1],
            team_size: 1,
            ..Default::default()
        };
        assert_eq!(gate_state(&f), GateState::Ready);
    }
}
