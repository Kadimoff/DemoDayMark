//! DemoDay wire types shared by the server (JSON, WebSocket) and the browser
//! (Leptos hydrate). Times are epoch milliseconds (server clock).

use super::reveal::{RevealEntry, RevealPublic};
use super::scoring::{Criterion, Results};
use super::timer::TimerState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageTeam {
    pub id: i64,
    pub name: String,
    pub project: String,
    /// 1-based position among active teams.
    pub index: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pres {
    pub file_id: i64,
    pub url: String,
    pub pages: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextTeam {
    pub id: i64,
    pub name: String,
    pub project: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageShow {
    /// "auto": the presentation when there is one, else the big timer; "timer": always the timer.
    pub mode: String,
    pub slide: i64,
    pub pres: Option<Pres>,
    pub next: Option<NextTeam>,
    pub last5: bool,
    pub sound: bool,
    pub team_slides: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StagePayload {
    pub event_name: String,
    pub event_date: String,
    pub team: Option<StageTeam>,
    pub timer: TimerState,
    pub server_now: i64,
    pub show: StageShow,
    pub locked: bool,
}

/// Everything a public screen gets at connect time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicState {
    pub stage: StagePayload,
    pub reveal: RevealPublic,
    /// The viewer is a coordinator of this organisation: clicker keys may turn slides.
    pub can_control: bool,
}

/// Server -> browser WebSocket messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum WsMsg {
    Hello {
        server_now: i64,
        stage: StagePayload,
        reveal: RevealPublic,
        can_control: bool,
    },
    Stage {
        stage: StagePayload,
    },
    Reveal {
        reveal: RevealPublic,
    },
    /// Coordinator: scores changed, fetch results again.
    Results,
    /// Coordinator: live draft progress of one juror (count only, never values).
    Progress {
        juror_id: i64,
        team_id: i64,
        filled: i64,
    },
    /// Coordinator: online jurors.
    Presence {
        online: Vec<i64>,
    },
    Locked {
        locked: bool,
    },
    /// Settings, teams or rubric changed: fetch the state again.
    Config,
    /// Juror: the coordinator asks for the missing score of the team on stage.
    Nudge {
        team_id: i64,
    },
    /// Team or coordinator notice.
    Notice {
        title: String,
        body: String,
    },
    /// The session ended (event archived, juror removed): go to the start page.
    Bye,
    Pong {
        server_now: i64,
    },
}

/// Browser -> server WebSocket messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum WsIn {
    Ping,
    /// Juror: how many criteria of a draft are filled.
    Progress {
        team_id: i64,
        filled: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamPublic {
    pub id: i64,
    pub name: String,
    pub project: String,
    pub order_index: i64,
    pub active: bool,
    pub entry_score: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MyScore {
    pub team_id: i64,
    pub values: BTreeMap<String, f64>,
    pub note: String,
    pub tags: Vec<String>,
    pub updated_at: i64,
    pub total: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JurorMaterial {
    pub team_id: i64,
    pub pres_url: Option<String>,
    pub site_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JurorState {
    pub me_id: i64,
    pub me_name: String,
    pub locked: bool,
    pub show_total: bool,
    pub stage: StagePayload,
    pub teams: Vec<TeamPublic>,
    pub criteria: Vec<Criterion>,
    pub include_entry: bool,
    pub entry_max: f64,
    pub feedback_tags: Vec<String>,
    pub my_scores: Vec<MyScore>,
    pub materials: Option<Vec<JurorMaterial>>,
    pub slug: String,
}

/// A juror's score op (phone outbox). `op_id` makes retries idempotent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreSubmit {
    pub team_id: i64,
    pub values: BTreeMap<String, f64>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub op_id: Option<String>,
    #[serde(default)]
    pub client_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreResult {
    pub team_id: i64,
    pub values: BTreeMap<String, f64>,
    pub note: String,
    pub tags: Vec<String>,
    pub updated_at: i64,
    pub total: Option<f64>,
    pub op_id: Option<String>,
    #[serde(default)]
    pub duplicate: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiError {
    pub error: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamFileInfo {
    pub id: i64,
    pub name: String,
    pub ext: String,
    pub size: i64,
    pub pages: Option<i64>,
    pub url: String,
    pub created_at: i64,
    pub missing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    /// 1-based position in the running order (0 = not in the order).
    pub position: usize,
    pub total: usize,
    /// Index of the team on stage (1-based, 0 = nobody).
    pub current: usize,
    pub on_stage: bool,
    /// Teams before this one (None when already presented or not in the order).
    pub ahead: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamState {
    pub id: i64,
    pub name: String,
    pub project: String,
    pub members: Vec<String>,
    pub site_url: String,
    pub active: bool,
    pub event_name: String,
    pub event_date: String,
    pub deadline: Option<i64>,
    pub uploads_open: bool,
    pub pptx: bool,
    pub max_upload_mb: i64,
    pub presentation: Option<TeamFileInfo>,
    pub queue: Queue,
    pub stage: StagePayload,
    pub slide_control: bool,
    pub notices: Vec<Notice>,
    pub code: Option<String>,
    pub order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EventSettings {
    pub name: String,
    pub date: String,
    pub pitch_sec: i64,
    pub qa_sec: i64,
    pub include_entry: bool,
    pub entry_max: f64,
    pub show_juror_total: bool,
    pub min_jurors_for_rank: i64,
    pub feedback_tags: Vec<String>,
    pub upload_deadline: Option<i64>,
    pub jurors_see_materials: bool,
    pub last5: bool,
    pub sound: bool,
    pub team_slides: bool,
    pub reveal_top: i64,
    pub reveal_batch: i64,
    pub reveal_hide_scores: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminTeam {
    pub id: i64,
    pub name: String,
    pub project: String,
    pub order_index: i64,
    pub active: bool,
    pub entry_score: Option<f64>,
    pub code: Option<String>,
    pub link: Option<String>,
    pub presentation: Option<TeamFileInfo>,
    pub site_url: String,
    pub members: Vec<String>,
    pub linked_team: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminJuror {
    pub id: i64,
    pub name: String,
    pub active: bool,
    pub claimed: bool,
    pub online: bool,
    pub scored: i64,
    pub invite_expires_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevealStepInfo {
    pub kind: String,
    pub rank: i64,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevealAdmin {
    pub enabled: bool,
    pub step: usize,
    pub steps_total: usize,
    pub next: Option<RevealStepInfo>,
    pub snapshot_at: Option<i64>,
    pub entries: Vec<RevealEntry>,
    pub stale: bool,
    pub public: RevealPublic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminState {
    pub event_id: i64,
    pub program_id: i64,
    pub program_name: String,
    pub archived: bool,
    pub org_slug: String,
    pub settings: EventSettings,
    pub locked: bool,
    pub criteria: Vec<Criterion>,
    pub teams: Vec<AdminTeam>,
    pub jurors: Vec<AdminJuror>,
    pub results: Results,
    /// team id -> juror id -> filled criteria count of an unsent draft
    pub progress: Vec<(i64, i64, i64)>,
    pub stage: StagePayload,
    pub reveal: RevealAdmin,
    pub juror_pick_link: Option<String>,
    pub pptx: bool,
    pub notices: Vec<Notice>,
    /// Coordinator's manual final order (team ids), None = score order.
    #[serde(default)]
    pub final_order: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryValue {
    pub key: String,
    pub name: String,
    pub max: Option<f64>,
    pub v: f64,
    pub prev: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryRow {
    pub id: i64,
    pub kind: String,
    pub at: i64,
    pub juror_id: Option<i64>,
    pub juror_name: String,
    pub team_id: Option<i64>,
    pub team_name: String,
    pub values: Vec<HistoryValue>,
    pub total: Option<f64>,
    pub prev_total: Option<f64>,
    pub note: String,
    pub tags: Vec<String>,
    pub actor_name: String,
    pub count: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invite {
    pub juror_id: i64,
    pub name: String,
    pub link: String,
    pub qr_svg: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QrCard {
    pub title: String,
    pub sub: String,
    pub link: String,
    pub code: String,
    pub qr_svg: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QrSheet {
    pub event_name: String,
    pub teams: Vec<QrCard>,
    pub jurors: Vec<QrCard>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinInfo {
    pub valid: bool,
    pub event_name: String,
    pub reason: String,
}
