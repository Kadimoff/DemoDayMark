//! Data transfer types shared by server functions and components.

pub use domain::ranking::{Breakdown, Weights};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Me {
    pub user_id: i64,
    pub username: String,
    pub full_name: String,
    pub role: String,
    pub is_root: bool,
    pub org_name: String,
    pub program_id: Option<i64>,
    pub program_name: String,
    pub program_archived: bool,
    pub lang: String,
    pub theme: String,
    pub team_id: Option<i64>,
    pub team_name: String,
    pub org_slug: String,
    /// Unread in-app notifications.
    pub unread: i64,
    /// Open tasks (participants) or waiting hand-ins (mentors, coordinators).
    pub nav_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TaskRow {
    pub id: i64,
    pub title: String,
    pub due: String,
    /// Due within 48 hours and not handed in yet.
    pub soon: bool,
    pub due_ts: Option<i64>,
    pub status: String,
    pub overdue: bool,
    /// "team" | "user"
    pub owner_kind: String,
    pub weight: f64,
    pub quality: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModuleCard {
    pub id: i64,
    pub title: String,
    pub track: String,
    pub state: String,
    pub xp: i32,
    /// Share of topics marked, 0..=1.
    pub progress: f64,
    /// (title, marked)
    pub topics: Vec<(String, bool)>,
    /// Modules this one opens.
    pub unlocks: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ActivityRow {
    pub when: String,
    pub who: String,
    pub kind: String,
    pub subject: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HomeData {
    pub program_name: String,
    pub team: Option<(i64, String)>,
    pub due_soon: Vec<TaskRow>,
    pub current_module: Option<ModuleCard>,
    pub xp: i64,
    pub xp_total: i64,
    pub place: Option<usize>,
    pub people: usize,
    pub score: f64,
    pub modules_done: usize,
    pub modules_total: usize,
    pub recent: Vec<ActivityRow>,
    pub team_members: Vec<MemberRow>,
    pub next_gate: Option<GateDto>,
    pub team_place: Option<usize>,
    pub teams_total: usize,
    pub user_id: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TrackDto {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub position: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MapModule {
    pub id: i64,
    pub track_id: i64,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub xp: i32,
    pub state: String,
    pub check_kind: String,
    /// Share of topics marked (in progress modules), 0..=1.
    pub progress: f64,
    pub summary: String,
}

/// A milestone gate drawn on the map after its last required module.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MapGate {
    pub title: String,
    /// Column position (between module columns, e.g. 2.5).
    pub at: f64,
    pub passed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MapData {
    pub tracks: Vec<TrackDto>,
    pub modules: Vec<MapModule>,
    /// (module, prerequisite)
    pub edges: Vec<(i64, i64)>,
    pub gates: Vec<MapGate>,
    pub personal: bool,
    pub xp: i64,
    pub xp_total: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ItemDto {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub url: Option<String>,
    pub marked: bool,
    /// Quiz options (the answer stays on the server).
    pub options: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModulePage {
    pub id: i64,
    pub title: String,
    pub summary: String,
    pub track: String,
    pub xp: i32,
    pub check_kind: String,
    pub state: String,
    pub items: Vec<ItemDto>,
    /// (id, title, done)
    pub prereqs: Vec<(i64, String, bool)>,
    pub quiz_score: Option<f64>,
    pub practical_text: Option<String>,
    pub practical_url: Option<String>,
    pub can_act: bool,
    pub skills: Vec<(String, f64)>,
    /// Modules this one opens.
    pub unlocks: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CriterionDto {
    pub id: i64,
    pub title: String,
    pub max_score: i32,
    pub weight: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ReviewDto {
    pub reviewer: String,
    pub at: String,
    pub decision: String,
    pub total: Option<f64>,
    pub comment: String,
    /// (criterion title, score, max)
    pub scores: Vec<(String, i32, i32)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SubmissionDto {
    pub id: i64,
    pub version: i32,
    pub by: String,
    pub at: String,
    pub late: bool,
    pub link: Option<String>,
    pub body: Option<String>,
    pub file_name: Option<String>,
    pub file_size: Option<i64>,
    pub reviews: Vec<ReviewDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TaskPage {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub due: String,
    pub overdue: bool,
    pub weight: f64,
    pub submission_kind: String,
    /// "team" | "user" | "all"
    pub assignee_kind: String,
    pub owner_label: String,
    pub status: String,
    pub can_start: bool,
    pub can_submit: bool,
    pub criteria: Vec<CriterionDto>,
    pub submissions: Vec<SubmissionDto>,
    pub max_upload_mb: u64,
    pub soon: bool,
    pub created_by: String,
    pub created_at: String,
    pub mentors: Vec<String>,
    pub can_edit: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RankRow {
    pub place: usize,
    pub id: i64,
    pub name: String,
    pub team: Option<String>,
    pub b: Breakdown,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RankingData {
    pub weights: Weights,
    pub people: Vec<RankRow>,
    pub teams: Vec<RankRow>,
    pub me: Option<i64>,
    pub my_team: Option<i64>,
    pub can_export: bool,
    pub public_url: Option<String>,
    /// (team id, members)
    pub team_sizes: Vec<(i64, usize)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SkillScore {
    pub name: String,
    pub value: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DoneModule {
    pub id: i64,
    pub title: String,
    pub track: String,
    pub at: String,
    pub xp: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProfileData {
    pub user_id: i64,
    pub full_name: String,
    pub username: String,
    pub role: String,
    pub org_name: String,
    pub program_name: String,
    pub team: Option<(i64, String)>,
    pub skills: Vec<SkillScore>,
    pub modules_done: Vec<DoneModule>,
    pub badges: Vec<String>,
    pub tasks: Vec<TaskRow>,
    pub place: Option<usize>,
    pub people: usize,
    pub b: Option<Breakdown>,
    pub is_me: bool,
    pub weights: Weights,
    /// Programme median per skill (same order as `skills`).
    pub median: Vec<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MemberRow {
    pub id: i64,
    pub name: String,
    pub xp: i64,
    pub modules_done: usize,
    pub score: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GateDto {
    pub id: i64,
    pub title: String,
    pub state: String,
    pub progress: f64,
    pub requirements: Vec<(String, bool)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TeamPage {
    pub id: i64,
    pub name: String,
    pub members: Vec<MemberRow>,
    pub mentors: Vec<String>,
    pub progress: f64,
    pub gates: Vec<GateDto>,
    pub tasks: Vec<TaskRow>,
    pub can_approve: bool,
    pub place: Option<usize>,
    pub score: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QueueItem {
    pub submission_id: i64,
    pub task_id: i64,
    pub task_title: String,
    pub owner: String,
    pub by: String,
    pub version: i32,
    pub at: String,
    pub late: bool,
    pub decision: Option<String>,
    /// Hours since the hand-in.
    pub waiting_h: i64,
    /// (link, text, file) present
    pub kinds: (bool, bool, bool),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PracticalItem {
    pub user_id: i64,
    pub user_name: String,
    pub module_id: i64,
    pub module_title: String,
    pub text: String,
    pub url: Option<String>,
    pub at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ReviewQueue {
    pub waiting: Vec<QueueItem>,
    pub done: Vec<QueueItem>,
    pub practicals: Vec<PracticalItem>,
    /// (team id, name, modules done share)
    pub teams: Vec<(i64, String, f64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ReviewPage {
    pub threshold: Option<f64>,
    pub submission: SubmissionDto,
    pub task_id: i64,
    pub task_title: String,
    pub task_description: String,
    pub owner: String,
    pub criteria: Vec<CriterionDto>,
    pub history: Vec<SubmissionDto>,
    pub can_review: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RiskRow {
    pub kind: String,
    pub id: i64,
    pub name: String,
    /// i18n key of the reason
    pub reason: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Dashboard {
    pub program_name: String,
    pub participants: i64,
    pub teams: i64,
    pub mentors: i64,
    pub modules: i64,
    pub tasks: i64,
    pub waiting_reviews: i64,
    pub heat_modules: Vec<(i64, String)>,
    /// (team id, team name, share of members done per module)
    pub heat_rows: Vec<(i64, String, Vec<f64>)>,
    /// (module id, title, track name) in heatmap column order
    pub heat_cols: Vec<(i64, String, String)>,
    /// late flags per heat row, same order as heat_rows: column indexes
    pub heat_late: Vec<Vec<usize>>,
    pub at_risk: Vec<RiskRow>,
    pub recent: Vec<ActivityRow>,
    pub avg_progress: f64,
    pub overdue: i64,
    pub oldest_wait_h: i64,
    pub gates_ready: i64,
    pub public_url: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProgramDto {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub starts_on: String,
    pub ends_on: String,
    /// yyyy-mm-dd for date inputs
    pub starts_iso: String,
    pub ends_iso: String,
    pub status: String,
    pub current: bool,
    pub public_leaderboard: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProgramsData {
    pub programs: Vec<ProgramDto>,
    pub weights: Weights,
    pub org_slug: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SkillDto {
    pub id: i64,
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AdminItem {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub url: Option<String>,
    /// Quiz options and the right answer (0-based); coordinator only.
    pub options: Vec<String>,
    pub answer: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AdminModule {
    pub id: i64,
    pub track_id: i64,
    pub track: String,
    pub title: String,
    pub summary: String,
    pub xp: i32,
    pub x: i32,
    pub y: i32,
    pub check_kind: String,
    pub prereqs: Vec<(i64, String)>,
    pub items: Vec<AdminItem>,
    /// (skill id, skill name, weight)
    pub skill_weights: Vec<(i64, String, f64)>,
    /// Participants who started or finished it (delete is blocked then).
    pub learners: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MapAdmin {
    pub skills: Vec<SkillDto>,
    pub tracks: Vec<TrackDto>,
    pub modules: Vec<AdminModule>,
    /// (module, prerequisite)
    pub edges: Vec<(i64, i64)>,
    pub gates: Vec<MapGate>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AdminTask {
    pub id: i64,
    pub title: String,
    pub assignee: String,
    pub due: String,
    pub weight: f64,
    pub rubric: Option<String>,
    pub submissions: i64,
    pub reviewed: i64,
    pub description: String,
    /// "all", "team:<id>" or "user:<id>"
    pub assignee_key: String,
    /// yyyy-mm-ddThh:mm (Baku time) for datetime inputs
    pub due_local: String,
    pub rubric_id: Option<i64>,
    pub submission_kind: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RubricDto {
    pub id: i64,
    pub name: String,
    pub criteria: Vec<CriterionDto>,
    pub tasks: i64,
    /// Reviews were scored with it: criteria are frozen.
    pub frozen: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TasksAdmin {
    pub tasks: Vec<AdminTask>,
    pub rubrics: Vec<RubricDto>,
    pub teams: Vec<(i64, String)>,
    pub participants: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PersonRow {
    pub id: i64,
    pub name: String,
    pub username: String,
    pub role: String,
    pub team: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TeamAdmin {
    pub id: i64,
    pub name: String,
    pub members: i64,
    pub mentors: Vec<(i64, String)>,
    pub tasks: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct InviteDto {
    pub id: i64,
    pub code: String,
    pub role: String,
    pub team: Option<String>,
    pub uses: i32,
    pub max_uses: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PeopleAdmin {
    pub members: Vec<PersonRow>,
    pub teams: Vec<TeamAdmin>,
    pub mentors: Vec<(i64, String)>,
    pub participants: Vec<(i64, String)>,
    pub invites: Vec<InviteDto>,
    pub milestones: Vec<MilestoneAdmin>,
    /// (id, title) of modules and tasks for gate requirements
    pub modules: Vec<(i64, String)>,
    pub tasks: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MilestoneAdmin {
    pub id: i64,
    pub title: String,
    pub modules: Vec<i64>,
    pub tasks: Vec<i64>,
    pub passed: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OrgRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub active: bool,
    pub coordinators: Vec<String>,
    pub programs: i64,
    pub users: i64,
    pub participants: i64,
    pub mentors: i64,
    pub teams: i64,
    pub submissions: i64,
    pub last_activity: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ContactRequestDto {
    pub id: i64,
    pub name: String,
    pub org_name: String,
    pub email: String,
    pub phone: String,
    pub kind: String,
    pub message: String,
    pub lang: String,
    pub at: String,
    pub handled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct PlatformStats {
    pub orgs: i64,
    pub active_orgs: i64,
    pub programs: i64,
    pub active_programs: i64,
    pub users: i64,
    pub participants: i64,
    pub submissions: i64,
    pub reviews: i64,
    pub logins_7d: i64,
    pub requests_open: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RootData {
    pub stats: PlatformStats,
    pub orgs: Vec<OrgRow>,
    pub requests: Vec<ContactRequestDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NotificationDto {
    pub id: i64,
    pub kind: String,
    pub subject: String,
    pub link: String,
    pub at: String,
    pub read: bool,
}

/// Public leaderboard row: display name, team and score parts only.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PublicRow {
    pub place: usize,
    pub name: String,
    pub team: Option<String>,
    pub score: f64,
    pub xp_pts: f64,
    pub quality_pts: f64,
    pub on_time_pts: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PublicRanking {
    pub org_name: String,
    pub program_name: String,
    pub weights: Weights,
    pub people: Vec<PublicRow>,
    pub teams: Vec<PublicRow>,
}

/// Rubric criterion row sent by the rubric editor.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CriterionInput {
    pub title: String,
    pub max_score: i32,
    pub weight: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct InviteInfo {
    pub org_name: String,
    pub program_name: String,
    pub role: String,
    pub team: Option<String>,
}

/// Rubric score sent by the review form.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreInput {
    pub criterion_id: i64,
    pub score: i32,
}
