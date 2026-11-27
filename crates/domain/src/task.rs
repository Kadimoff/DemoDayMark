//! Task status machine.
//!
//! `assigned -> in_progress -> submitted -> (accepted | revise)`, and
//! `revise -> submitted` again with a new submission version. A participant
//! may submit straight from `assigned`. Accepted is final.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum TaskStatus {
    Assigned,
    InProgress,
    Submitted,
    Accepted,
    Revise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskAction {
    Start,
    Submit,
    Accept,
    RequestRevision,
}

impl TaskStatus {
    pub fn code(self) -> &'static str {
        match self {
            TaskStatus::Assigned => "assigned",
            TaskStatus::InProgress => "in_progress",
            TaskStatus::Submitted => "submitted",
            TaskStatus::Accepted => "accepted",
            TaskStatus::Revise => "revise",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        Some(match s {
            "assigned" => TaskStatus::Assigned,
            "in_progress" => TaskStatus::InProgress,
            "submitted" => TaskStatus::Submitted,
            "accepted" => TaskStatus::Accepted,
            "revise" => TaskStatus::Revise,
            _ => return None,
        })
    }

    /// Apply an action; `None` means the transition is not allowed.
    pub fn apply(self, action: TaskAction) -> Option<TaskStatus> {
        use TaskAction::*;
        use TaskStatus::*;
        match (self, action) {
            (Assigned, Start) => Some(InProgress),
            (Assigned | InProgress | Revise, Submit) => Some(Submitted),
            (Submitted, Accept) => Some(Accepted),
            (Submitted, RequestRevision) => Some(Revise),
            _ => None,
        }
    }

    /// Whether the owner can still hand in work.
    pub fn can_submit(self) -> bool {
        self.apply(TaskAction::Submit).is_some()
    }

    pub fn is_open(self) -> bool {
        !matches!(self, TaskStatus::Accepted)
    }
}

/// Derive the current status from stored facts (what the database keeps).
pub fn derive_status(started: bool, latest_submission: Option<LatestSubmission>) -> TaskStatus {
    match latest_submission {
        None if started => TaskStatus::InProgress,
        None => TaskStatus::Assigned,
        Some(s) => match s.decision {
            None => TaskStatus::Submitted,
            Some(true) => TaskStatus::Accepted,
            Some(false) => TaskStatus::Revise,
        },
    }
}

/// Latest submission and, if reviewed, whether it was accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatestSubmission {
    pub decision: Option<bool>,
}

/// A submission counts as late when it arrives after the due time (unix seconds).
pub fn is_late(due_at: Option<i64>, submitted_at: i64) -> bool {
    matches!(due_at, Some(d) if submitted_at > d)
}

/// Overdue: past due and nothing handed in yet.
pub fn is_overdue(due_at: Option<i64>, now: i64, status: TaskStatus) -> bool {
    matches!(due_at, Some(d) if now > d)
        && matches!(status, TaskStatus::Assigned | TaskStatus::InProgress)
}

#[cfg(test)]
mod tests {
    use super::*;
    use TaskAction::*;
    use TaskStatus::*;

    #[test]
    fn happy_path() {
        let s = Assigned.apply(Start).unwrap();
        assert_eq!(s, InProgress);
        let s = s.apply(Submit).unwrap();
        assert_eq!(s, Submitted);
        assert_eq!(s.apply(Accept), Some(Accepted));
    }

    #[test]
    fn revise_loop() {
        let s = Assigned
            .apply(Submit)
            .unwrap()
            .apply(RequestRevision)
            .unwrap();
        assert_eq!(s, Revise);
        assert!(s.can_submit());
        assert_eq!(s.apply(Submit), Some(Submitted));
    }

    #[test]
    fn forbidden_transitions() {
        assert_eq!(Accepted.apply(Submit), None);
        assert_eq!(Assigned.apply(Accept), None);
        assert_eq!(InProgress.apply(RequestRevision), None);
        assert_eq!(Submitted.apply(Submit), None);
        assert_eq!(InProgress.apply(Start), None);
        assert!(!Accepted.is_open());
    }

    #[test]
    fn codes_roundtrip() {
        for s in [Assigned, InProgress, Submitted, Accepted, Revise] {
            assert_eq!(TaskStatus::from_code(s.code()), Some(s));
        }
        assert_eq!(TaskStatus::from_code("x"), None);
    }

    #[test]
    fn derive() {
        assert_eq!(derive_status(false, None), Assigned);
        assert_eq!(derive_status(true, None), InProgress);
        let sub = |d| Some(LatestSubmission { decision: d });
        assert_eq!(derive_status(true, sub(None)), Submitted);
        assert_eq!(derive_status(false, sub(Some(true))), Accepted);
        assert_eq!(derive_status(false, sub(Some(false))), Revise);
    }

    #[test]
    fn lateness() {
        assert!(is_late(Some(100), 101));
        assert!(!is_late(Some(100), 100));
        assert!(!is_late(None, 1_000_000));
        assert!(is_overdue(Some(100), 200, Assigned));
        assert!(!is_overdue(Some(100), 200, Submitted));
        assert!(!is_overdue(Some(300), 200, Assigned));
    }
}
