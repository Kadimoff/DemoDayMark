//! Programme facts loaded in a handful of queries; ranking, statuses, skill
//! profiles and dashboard numbers are computed from them with the domain crate.

use super::now_epoch;
use crate::ssr::AppResult;
use domain::map::Stored;
use domain::ranking::{self, Entry, Input, Ranked, TaskOutcome, Weights};
use domain::task::{derive_status, LatestSubmission, TaskStatus};
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    Team(i64),
    User(i64),
}

impl Owner {
    pub fn binds(self) -> (Option<i64>, Option<i64>) {
        match self {
            Owner::Team(t) => (Some(t), None),
            Owner::User(u) => (None, Some(u)),
        }
    }
    pub fn from_cols(team: Option<i64>, user: Option<i64>) -> Option<Owner> {
        match (team, user) {
            (Some(t), _) => Some(Owner::Team(t)),
            (None, Some(u)) => Some(Owner::User(u)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ModFact {
    pub id: i64,
    pub track_id: i64,
    pub title: String,
    pub xp: i32,
}

#[derive(Debug, Clone)]
pub struct TaskFact {
    pub id: i64,
    pub title: String,
    pub kind: String,
    pub team_id: Option<i64>,
    pub user_id: Option<i64>,
    pub due_at: Option<i64>,
    pub weight: f64,
}

#[derive(Debug, Clone, Default)]
pub struct OwnerSubs {
    pub first_at: Option<i64>,
    pub latest_id: Option<i64>,
    pub latest_version: i32,
    /// Decision on the latest submission (None = not reviewed).
    pub latest_decision: Option<bool>,
    /// Total of the most recent review on any version.
    pub quality: Option<f64>,
    pub started: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub now: i64,
    pub weights: Weights,
    pub modules: Vec<ModFact>,
    pub prereqs: Vec<(i64, i64)>,
    pub progress: HashMap<(i64, i64), (Stored, Option<i64>)>,
    pub participants: Vec<(i64, String)>,
    pub teams: Vec<(i64, String)>,
    pub team_of: HashMap<i64, i64>,
    pub tasks: Vec<TaskFact>,
    pub subs: HashMap<(i64, Owner), OwnerSubs>,
    pub last_activity: HashMap<i64, i64>,
    /// F2 DemoDay (branch f2-demoday): F1 team id -> DemoDay result (0..1).
    pub demoday: HashMap<i64, f64>,
}

fn stored(s: &str) -> Stored {
    match s {
        "done" => Stored::Done,
        "pending" => Stored::Pending,
        _ => Stored::InProgress,
    }
}

impl Facts {
    pub async fn load(pool: &PgPool, program_id: i64) -> AppResult<Facts> {
        let (weights,): (serde_json::Value,) =
            sqlx::query_as("select weights from programs where id = $1")
                .bind(program_id)
                .fetch_one(pool)
                .await?;
        let weights: Weights = serde_json::from_value(weights).unwrap_or_default();

        let modules: Vec<(i64, i64, String, i32)> = sqlx::query_as(
            "select id, track_id, title, xp from modules where program_id = $1 order by id",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let prereqs: Vec<(i64, i64)> = sqlx::query_as(
            "select mp.module_id, mp.prereq_id from module_prereqs mp join modules m on m.id = mp.module_id
              where m.program_id = $1",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let progress: Vec<(i64, i64, String, Option<i64>)> = sqlx::query_as(
            "select mp.user_id, mp.module_id, mp.status, extract(epoch from mp.completed_at)::bigint
               from module_progress mp join modules m on m.id = mp.module_id where m.program_id = $1",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let participants: Vec<(i64, String)> = sqlx::query_as(
            "select u.id, u.full_name from program_members pm join users u on u.id = pm.user_id
              where pm.program_id = $1 and pm.role = 'participant' and u.active order by u.full_name",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let teams: Vec<(i64, String)> =
            sqlx::query_as("select id, name from teams where program_id = $1 order by name")
                .bind(program_id)
                .fetch_all(pool)
                .await?;
        let tm: Vec<(i64, i64)> = sqlx::query_as(
            "select tm.user_id, tm.team_id from team_members tm join teams t on t.id = tm.team_id
              where t.program_id = $1",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let tasks: Vec<(i64, String, String, Option<i64>, Option<i64>, Option<i64>, f64)> = sqlx::query_as(
            "select id, title, assignee_kind, team_id, user_id, extract(epoch from due_at)::bigint, weight
               from tasks where program_id = $1 order by due_at nulls last, id",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let subs: Vec<(i64, i64, Option<i64>, Option<i64>, i32, i64)> = sqlx::query_as(
            "select s.id, s.task_id, s.owner_team_id, s.owner_user_id, s.version,
                    extract(epoch from s.submitted_at)::bigint
               from submissions s join tasks t on t.id = s.task_id where t.program_id = $1
              order by s.task_id, s.version",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let reviews: Vec<(i64, String, Option<f64>)> = sqlx::query_as(
            "select r.submission_id, r.decision, r.total from reviews r
               join submissions s on s.id = r.submission_id join tasks t on t.id = s.task_id
              where t.program_id = $1 order by r.created_at, r.id",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let starts: Vec<(i64, Option<i64>, Option<i64>)> = sqlx::query_as(
            "select ts.task_id, ts.owner_team_id, ts.owner_user_id from task_starts ts
               join tasks t on t.id = ts.task_id where t.program_id = $1",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;
        let act: Vec<(i64, i64)> = sqlx::query_as(
            "select user_id, extract(epoch from max(created_at))::bigint from activity_log
              where program_id = $1 and user_id is not null group by user_id",
        )
        .bind(program_id)
        .fetch_all(pool)
        .await?;

        let mut f = Facts {
            now: now_epoch(),
            weights,
            modules: modules
                .into_iter()
                .map(|(id, track_id, title, xp)| ModFact {
                    id,
                    track_id,
                    title,
                    xp,
                })
                .collect(),
            prereqs,
            progress: progress
                .into_iter()
                .map(|(u, m, s, at)| ((u, m), (stored(&s), at)))
                .collect(),
            participants,
            teams,
            team_of: tm.into_iter().collect(),
            tasks: tasks
                .into_iter()
                .map(
                    |(id, title, kind, team_id, user_id, due_at, weight)| TaskFact {
                        id,
                        title,
                        kind,
                        team_id,
                        user_id,
                        due_at,
                        weight,
                    },
                )
                .collect(),
            subs: HashMap::new(),
            last_activity: act.into_iter().collect(),
            // F2 DemoDay (branch f2-demoday)
            demoday: crate::ssr::dd_rank::scores(pool, program_id).await?,
        };
        // latest review per submission (rows are ordered by time)
        let mut rev: HashMap<i64, (bool, Option<f64>)> = HashMap::new();
        let mut rev_order: Vec<i64> = Vec::new();
        for (sid, decision, total) in reviews {
            rev.insert(sid, (decision == "accepted", total));
            rev_order.push(sid);
        }
        let mut sub_owner: HashMap<i64, (i64, Owner)> = HashMap::new();
        for (sid, task, team, user, version, at) in subs {
            let Some(owner) = Owner::from_cols(team, user) else {
                continue;
            };
            sub_owner.insert(sid, (task, owner));
            let e = f.subs.entry((task, owner)).or_default();
            if e.first_at.is_none() {
                e.first_at = Some(at);
            }
            if version >= e.latest_version {
                e.latest_version = version;
                e.latest_id = Some(sid);
                e.latest_decision = rev.get(&sid).map(|r| r.0);
            }
        }
        for sid in rev_order {
            if let (Some(key), Some(r)) = (sub_owner.get(&sid), rev.get(&sid)) {
                if let Some(e) = f.subs.get_mut(key) {
                    e.quality = r.1;
                }
            }
        }
        for (task, team, user) in starts {
            if let Some(owner) = Owner::from_cols(team, user) {
                f.subs.entry((task, owner)).or_default().started = true;
            }
        }
        Ok(f)
    }

    pub fn xp_total(&self) -> i64 {
        self.modules.iter().map(|m| m.xp as i64).sum()
    }

    pub fn xp_of(&self, user: i64) -> i64 {
        self.modules
            .iter()
            .filter(|m| matches!(self.progress.get(&(user, m.id)), Some((Stored::Done, _))))
            .map(|m| m.xp as i64)
            .sum()
    }

    pub fn modules_done(&self, user: i64) -> usize {
        self.modules
            .iter()
            .filter(|m| matches!(self.progress.get(&(user, m.id)), Some((Stored::Done, _))))
            .count()
    }

    pub fn module_progress_of(&self, user: i64) -> HashMap<i64, Stored> {
        self.modules
            .iter()
            .filter_map(|m| self.progress.get(&(user, m.id)).map(|(s, _)| (m.id, *s)))
            .collect()
    }

    /// Owner of a task from the point of view of a user (None if not assigned).
    pub fn owner_for_user(&self, t: &TaskFact, user: i64) -> Option<Owner> {
        let team = self.team_of.get(&user).copied();
        match t.kind.as_str() {
            "team" => {
                (t.team_id.is_some() && t.team_id == team).then(|| Owner::Team(t.team_id.unwrap()))
            }
            "user" => (t.user_id == Some(user)).then_some(Owner::User(user)),
            _ => Some(team.map(Owner::Team).unwrap_or(Owner::User(user))),
        }
    }

    pub fn tasks_for_user(&self, user: i64) -> Vec<(&TaskFact, Owner)> {
        self.tasks
            .iter()
            .filter_map(|t| self.owner_for_user(t, user).map(|o| (t, o)))
            .collect()
    }

    /// Tasks a team owns: its team tasks and every "all" task.
    pub fn tasks_for_team(&self, team: i64) -> Vec<(&TaskFact, Owner)> {
        self.tasks
            .iter()
            .filter(|t| (t.kind == "team" && t.team_id == Some(team)) || t.kind == "all")
            .map(|t| (t, Owner::Team(team)))
            .collect()
    }

    pub fn owner_subs(&self, task: i64, owner: Owner) -> Option<&OwnerSubs> {
        self.subs.get(&(task, owner))
    }

    pub fn status(&self, task: i64, owner: Owner) -> TaskStatus {
        match self.subs.get(&(task, owner)) {
            None => TaskStatus::Assigned,
            Some(s) => derive_status(
                s.started,
                s.latest_id.map(|_| LatestSubmission {
                    decision: s.latest_decision,
                }),
            ),
        }
    }

    pub fn outcome(&self, t: &TaskFact, owner: Owner) -> TaskOutcome {
        let s = self.subs.get(&(t.id, owner));
        TaskOutcome {
            weight: t.weight,
            quality: s.and_then(|s| s.quality),
            due_at: t.due_at,
            submitted_at: s.and_then(|s| s.first_at),
        }
    }

    pub fn input_for_user(&self, user: i64) -> Input {
        Input {
            xp_earned: self.xp_of(user),
            xp_total: self.xp_total(),
            tasks: self
                .tasks_for_user(user)
                .into_iter()
                .map(|(t, o)| self.outcome(t, o))
                .collect(),
            // F2 DemoDay (branch f2-demoday)
            demoday: self
                .team_of
                .get(&user)
                .and_then(|t| self.demoday.get(t))
                .copied(),
        }
    }

    pub fn members_of(&self, team: i64) -> Vec<i64> {
        let mut v: Vec<i64> = self
            .team_of
            .iter()
            .filter(|(_, t)| **t == team)
            .map(|(u, _)| *u)
            .collect();
        v.sort();
        v
    }

    pub fn input_for_team(&self, team: i64) -> Input {
        let members: Vec<i64> = self
            .members_of(team)
            .into_iter()
            .filter(|u| self.participants.iter().any(|p| p.0 == *u))
            .collect();
        Input {
            xp_earned: members.iter().map(|u| self.xp_of(*u)).sum(),
            xp_total: self.xp_total() * members.len().max(1) as i64,
            tasks: self
                .tasks_for_team(team)
                .into_iter()
                .map(|(t, o)| self.outcome(t, o))
                .collect(),
            // F2 DemoDay (branch f2-demoday)
            demoday: self.demoday.get(&team).copied(),
        }
    }

    pub fn rank_people(&self) -> Vec<Ranked<i64>> {
        ranking::rank(
            self.participants
                .iter()
                .map(|(id, name)| Entry {
                    key: *id,
                    name: name.clone(),
                    breakdown: ranking::score(&self.input_for_user(*id), self.weights, self.now),
                })
                .collect(),
        )
    }

    pub fn rank_teams(&self) -> Vec<Ranked<i64>> {
        ranking::rank(
            self.teams
                .iter()
                .map(|(id, name)| Entry {
                    key: *id,
                    name: name.clone(),
                    breakdown: ranking::score(&self.input_for_team(*id), self.weights, self.now),
                })
                .collect(),
        )
    }

    pub fn team_name(&self, team: i64) -> Option<String> {
        self.teams.iter().find(|t| t.0 == team).map(|t| t.1.clone())
    }

    pub fn user_team_name(&self, user: i64) -> Option<String> {
        self.team_of.get(&user).and_then(|t| self.team_name(*t))
    }

    /// Share of team members who finished each module.
    pub fn heat(&self, team: i64) -> Vec<f64> {
        let members = self.members_of(team);
        self.modules
            .iter()
            .map(|m| {
                if members.is_empty() {
                    return 0.0;
                }
                let done = members
                    .iter()
                    .filter(|u| matches!(self.progress.get(&(**u, m.id)), Some((Stored::Done, _))))
                    .count();
                done as f64 / members.len() as f64
            })
            .collect()
    }

    /// Heatmap level per module (same order as `modules`): 0 not started,
    /// 1 started, 2 half or more done, 3 waiting for a check, 4 all done.
    pub fn heat_levels(&self, team: i64) -> Vec<u8> {
        let members = self.members_of(team);
        self.modules
            .iter()
            .map(|m| {
                if members.is_empty() {
                    return 0;
                }
                let st: Vec<Option<Stored>> = members
                    .iter()
                    .map(|u| self.progress.get(&(*u, m.id)).map(|p| p.0))
                    .collect();
                let done = st.iter().filter(|s| **s == Some(Stored::Done)).count();
                let pending = st.contains(&Some(Stored::Pending));
                let started = st.iter().any(|s| s.is_some());
                if done == members.len() {
                    4
                } else if pending {
                    3
                } else if done > 0 && done * 2 >= members.len() {
                    2
                } else if started {
                    1
                } else {
                    0
                }
            })
            .collect()
    }

    /// Users that have overdue tasks (count) and users without activity for `days`.
    pub fn overdue_by_owner(&self) -> BTreeMap<(u8, i64), usize> {
        let mut out = BTreeMap::new();
        let mut seen = HashSet::new();
        for p in &self.participants {
            for (t, o) in self.tasks_for_user(p.0) {
                if !seen.insert((t.id, o)) {
                    continue;
                }
                let st = self.status(t.id, o);
                if domain::task::is_overdue(t.due_at, self.now, st) {
                    let key = match o {
                        Owner::Team(x) => (0u8, x),
                        Owner::User(x) => (1u8, x),
                    };
                    *out.entry(key).or_insert(0) += 1;
                }
            }
        }
        out
    }
}
