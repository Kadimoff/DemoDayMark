//! DemoDay data access (sqlx, runtime queries). Every query is scoped by the
//! event id, and the event is always resolved from the caller's session
//! (coordinator programme, juror or team session, or the public org slug).

use domain::demoday::api::*;
use domain::demoday::reveal::{self, RevealPublic, RevealSnapshot};
use domain::demoday::scoring::{self, Criterion, Results, ScoreJuror, ScoreRow, ScoreTeam, Values};
use domain::demoday::timer::TimerState;
use serde_json::Value;
use sqlx::PgPool;

pub type DbResult<T> = Result<T, sqlx::Error>;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EventRow {
    pub id: i64,
    pub org_id: i64,
    pub program_id: i64,
    pub name: String,
    pub date: String,
    pub current_team_id: Option<i64>,
    pub timer_visible: bool,
    pub timer_running: bool,
    pub timer_offset_sec: f64,
    pub timer_anchor_at: Option<i64>,
    pub pitch_sec: i32,
    pub qa_sec: i32,
    pub locked: bool,
    pub show_juror_total: bool,
    pub include_entry: bool,
    pub entry_max: f64,
    pub min_jurors_for_rank: i32,
    pub feedback_tags: Value,
    pub reveal_enabled: bool,
    pub reveal_step: i32,
    pub reveal_snapshot: Option<Value>,
    pub reveal_top: i32,
    pub reveal_batch: i32,
    pub reveal_hide_scores: bool,
    pub final_order: Option<Value>,
    pub upload_deadline: Option<i64>,
    pub jurors_see_materials: bool,
    pub stage_mode: String,
    pub stage_slide: i32,
    pub team_slide_control: bool,
    pub last5_fx: bool,
    pub stage_sound: bool,
    pub juror_pick_code: Option<String>,
    pub live_at: Option<i64>,
    pub created_at: i64,
    pub program_name: String,
    pub archived: bool,
    pub org_slug: String,
    pub org_active: bool,
}

const EV_SELECT: &str = "select e.*, p.name as program_name, (p.status = 'archived') as archived,
        o.slug as org_slug, o.active as org_active
   from dd_events e join programs p on p.id = e.program_id join orgs o on o.id = e.org_id";

impl EventRow {
    pub fn timer(&self) -> TimerState {
        TimerState {
            visible: self.timer_visible,
            running: self.timer_running,
            offset_sec: self.timer_offset_sec,
            anchor_at: self.timer_anchor_at,
            pitch_sec: self.pitch_sec as i64,
            qa_sec: self.qa_sec as i64,
        }
    }
    pub fn tags(&self) -> Vec<String> {
        str_list(&self.feedback_tags)
    }
    pub fn final_order_ids(&self) -> Option<Vec<i64>> {
        self.final_order
            .as_ref()
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_i64()).collect::<Vec<_>>())
            .filter(|v| !v.is_empty())
    }
    pub fn snapshot(&self) -> Option<RevealSnapshot> {
        self.reveal_snapshot
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok())
    }
    pub fn settings(&self) -> EventSettings {
        EventSettings {
            name: self.name.clone(),
            date: self.date.clone(),
            pitch_sec: self.pitch_sec as i64,
            qa_sec: self.qa_sec as i64,
            include_entry: self.include_entry,
            entry_max: self.entry_max,
            show_juror_total: self.show_juror_total,
            min_jurors_for_rank: self.min_jurors_for_rank as i64,
            feedback_tags: self.tags(),
            upload_deadline: self.upload_deadline,
            jurors_see_materials: self.jurors_see_materials,
            last5: self.last5_fx,
            sound: self.stage_sound,
            team_slides: self.team_slide_control,
            reveal_top: self.reveal_top as i64,
            reveal_batch: self.reveal_batch as i64,
            reveal_hide_scores: self.reveal_hide_scores,
        }
    }
    /// Sessions and public screens only work for an active programme of an active org.
    pub fn usable(&self) -> bool {
        !self.archived && self.org_active
    }
}

pub fn str_list(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// JSON object -> criterion values; anything that is not a number becomes NaN (never complete).
pub fn values_of(v: &Value) -> Values {
    v.as_object()
        .map(|o| {
            o.iter()
                .map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(f64::NAN)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn values_json(v: &Values) -> Value {
    Value::Object(
        v.iter()
            .map(|(k, x)| {
                let n = if x.fract() == 0.0 && x.abs() < 1e15 {
                    Value::from(*x as i64)
                } else {
                    serde_json::Number::from_f64(*x)
                        .map(Value::Number)
                        .unwrap_or(Value::Null)
                };
                (k.clone(), n)
            })
            .collect(),
    )
}

pub async fn event_by_id(pool: &PgPool, id: i64) -> DbResult<Option<EventRow>> {
    sqlx::query_as::<_, EventRow>(&format!("{EV_SELECT} where e.id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn event_for_program(
    pool: &PgPool,
    program: i64,
    org: i64,
) -> DbResult<Option<EventRow>> {
    sqlx::query_as::<_, EventRow>(&format!(
        "{EV_SELECT} where e.program_id = $1 and e.org_id = $2"
    ))
    .bind(program)
    .bind(org)
    .fetch_optional(pool)
    .await
}

/// The DemoDay the org's public screens show: active programme, latest stage activity first.
pub async fn live_event_for_slug(pool: &PgPool, slug: &str) -> DbResult<Option<EventRow>> {
    sqlx::query_as::<_, EventRow>(&format!(
        "{EV_SELECT} where lower(o.slug) = lower($1) and o.active and p.status = 'active'
          order by e.live_at desc nulls last, e.id desc limit 1"
    ))
    .bind(slug)
    .fetch_optional(pool)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TeamRow {
    pub id: i64,
    pub event_id: i64,
    pub team_id: Option<i64>,
    pub name: String,
    pub project: String,
    pub order_index: i32,
    pub active: bool,
    pub entry_score: Option<f64>,
    pub members: Value,
    pub site_url: String,
    pub code: Option<String>,
    pub extend_until: Option<i64>,
}

impl TeamRow {
    pub fn public(&self) -> TeamPublic {
        TeamPublic {
            id: self.id,
            name: self.name.clone(),
            project: self.project.clone(),
            order_index: self.order_index as i64,
            active: self.active,
            entry_score: self.entry_score,
        }
    }
    pub fn score_team(&self) -> ScoreTeam {
        ScoreTeam {
            id: self.id,
            name: self.name.clone(),
            project: self.project.clone(),
            order_index: self.order_index as i64,
            active: self.active,
            entry_score: self.entry_score,
        }
    }
}

pub async fn teams(pool: &PgPool, event: i64) -> DbResult<Vec<TeamRow>> {
    sqlx::query_as::<_, TeamRow>(
        "select id, event_id, team_id, name, project, order_index, active, entry_score, members, site_url, code, extend_until
           from dd_teams where event_id = $1 order by order_index, id",
    )
    .bind(event)
    .fetch_all(pool)
    .await
}

pub async fn team(pool: &PgPool, event: i64, id: i64) -> DbResult<Option<TeamRow>> {
    sqlx::query_as::<_, TeamRow>(
        "select id, event_id, team_id, name, project, order_index, active, entry_score, members, site_url, code, extend_until
           from dd_teams where event_id = $1 and id = $2",
    )
    .bind(event)
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn criteria(pool: &PgPool, event: i64) -> DbResult<Vec<Criterion>> {
    let rows: Vec<(i64, String, String, String, i32, i32)> = sqlx::query_as(
        "select id, key, name, description, max_score, order_index from dd_criteria
          where event_id = $1 order by order_index, id",
    )
    .bind(event)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, key, name, description, max, order)| Criterion {
            id,
            key,
            name,
            description,
            max_score: max as i64,
            order_index: order as i64,
        })
        .collect())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct JurorRow {
    pub id: i64,
    pub display_name: String,
    pub active: bool,
    pub claimed_at: Option<i64>,
}

pub async fn jurors(pool: &PgPool, event: i64) -> DbResult<Vec<JurorRow>> {
    sqlx::query_as::<_, JurorRow>(
        "select id, display_name, active, claimed_at from dd_jurors where event_id = $1 order by id",
    )
    .bind(event)
    .fetch_all(pool)
    .await
}

#[derive(Debug, Clone)]
pub struct ScoreDb {
    pub juror_id: i64,
    pub team_id: i64,
    pub values: Values,
    pub note: String,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

pub async fn scores(pool: &PgPool, event: i64, juror: Option<i64>) -> DbResult<Vec<ScoreDb>> {
    let rows: Vec<(i64, i64, Value, String, Value, i64, i64)> = sqlx::query_as(
        "select juror_id, team_id, vals, note, tags, created_at, updated_at from dd_scores
          where event_id = $1 and ($2::bigint is null or juror_id = $2) order by id",
    )
    .bind(event)
    .bind(juror)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(j, t, v, note, tags, c, u)| ScoreDb {
            juror_id: j,
            team_id: t,
            values: values_of(&v),
            note,
            tags: str_list(&tags),
            created_at: c,
            updated_at: u,
        })
        .collect())
}

/// Ranking of one event, computed exactly like the old app (shared/scoring.ts).
pub async fn results(pool: &PgPool, ev: &EventRow) -> DbResult<Results> {
    let teams = teams(pool, ev.id).await?;
    let crit = criteria(pool, ev.id).await?;
    let jur = jurors(pool, ev.id).await?;
    let sc = scores(pool, ev.id, None).await?;
    Ok(compute(ev, &teams, &jur, &crit, &sc))
}

pub fn compute(
    ev: &EventRow,
    teams: &[TeamRow],
    jurors: &[JurorRow],
    crit: &[Criterion],
    sc: &[ScoreDb],
) -> Results {
    let st: Vec<ScoreTeam> = teams.iter().map(|t| t.score_team()).collect();
    let sj: Vec<ScoreJuror> = jurors
        .iter()
        .map(|j| ScoreJuror {
            id: j.id,
            name: j.display_name.clone(),
            active: j.active,
        })
        .collect();
    let rows: Vec<ScoreRow> = sc
        .iter()
        .map(|s| ScoreRow {
            juror_id: s.juror_id,
            team_id: s.team_id,
            values: s.values.clone(),
        })
        .collect();
    scoring::compute_results(&scoring::ResultsInput {
        teams: &st,
        jurors: &sj,
        criteria: crit,
        scores: &rows,
        min_jurors_for_rank: ev.min_jurors_for_rank.max(0) as u32,
        include_entry: ev.include_entry,
        entry_max: ev.entry_max,
    })
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FileRow {
    pub id: i64,
    pub team_id: i64,
    pub path: String,
    pub pdf_path: Option<String>,
    pub orig_name: String,
    pub ext: String,
    pub size: i64,
    pub pages: Option<i32>,
    pub conv: Option<String>,
    pub missing: bool,
    pub created_at: i64,
}

impl FileRow {
    /// The file a PDF viewer can show (the PDF itself or the converted PPTX).
    pub fn viewable(&self) -> Option<&str> {
        if self.missing {
            return None;
        }
        if self.ext == "pdf" {
            Some(&self.path)
        } else {
            self.pdf_path.as_deref()
        }
    }
    pub fn info(&self, url: String) -> TeamFileInfo {
        TeamFileInfo {
            id: self.id,
            name: self.orig_name.clone(),
            ext: self.ext.clone(),
            size: self.size,
            pages: self.pages.map(|p| p as i64),
            url,
            created_at: self.created_at,
            missing: self.missing,
        }
    }
}

pub async fn active_presentation(pool: &PgPool, team: i64) -> DbResult<Option<FileRow>> {
    sqlx::query_as::<_, FileRow>(
        "select id, team_id, path, pdf_path, orig_name, ext, size, pages, conv, missing, created_at
           from dd_team_files where team_id = $1 and kind = 'presentation' and active
          order by id desc limit 1",
    )
    .bind(team)
    .fetch_optional(pool)
    .await
}

pub async fn file(pool: &PgPool, event: i64, id: i64) -> DbResult<Option<FileRow>> {
    sqlx::query_as::<_, FileRow>(
        "select id, team_id, path, pdf_path, orig_name, ext, size, pages, conv, missing, created_at
           from dd_team_files where event_id = $1 and id = $2",
    )
    .bind(event)
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub fn pres_url(slug: &str, file_id: i64) -> String {
    format!("/dd/api/o/{slug}/pres/{file_id}")
}

/// What every screen (even anonymous projectors) may see. Never scores.
pub async fn stage(pool: &PgPool, ev: &EventRow) -> DbResult<StagePayload> {
    let all = teams(pool, ev.id).await?;
    let active: Vec<&TeamRow> = all.iter().filter(|t| t.active).collect();
    let i = ev
        .current_team_id
        .and_then(|c| active.iter().position(|t| t.id == c));
    let team = i.map(|i| StageTeam {
        id: active[i].id,
        name: active[i].name.clone(),
        project: active[i].project.clone(),
        index: i + 1,
        total: active.len(),
    });
    let next = match i {
        Some(i) => active.get(i + 1),
        None => active.first(),
    }
    .map(|t| NextTeam {
        id: t.id,
        name: t.name.clone(),
        project: t.project.clone(),
    });
    let pres = match &team {
        Some(t) => active_presentation(pool, t.id).await?.and_then(|f| {
            f.viewable().map(|_| Pres {
                file_id: f.id,
                url: pres_url(&ev.org_slug, f.id),
                pages: f.pages.map(|p| p as i64),
            })
        }),
        None => None,
    };
    Ok(StagePayload {
        event_name: ev.name.clone(),
        event_date: ev.date.clone(),
        team,
        timer: ev.timer(),
        server_now: now_ms(),
        show: StageShow {
            mode: ev.stage_mode.clone(),
            slide: ev.stage_slide.max(1) as i64,
            pres,
            next,
            last5: ev.last5_fx,
            sound: ev.stage_sound,
            team_slides: ev.team_slide_control,
        },
        locked: ev.locked,
    })
}

pub fn reveal_public(ev: &EventRow) -> RevealPublic {
    let snap = ev.snapshot();
    reveal::public_view(
        snap.as_ref(),
        ev.reveal_step.max(0) as usize,
        ev.reveal_enabled,
        &ev.name,
        ev.reveal_hide_scores,
    )
}

/// Freezes the current ranking for the reveal.
pub async fn make_snapshot(pool: &PgPool, ev: &EventRow) -> DbResult<RevealSnapshot> {
    let r = results(pool, ev).await?;
    let by_score: Vec<reveal::RevealEntry> = r
        .ranking
        .iter()
        .filter(|x| x.score.is_some() && x.rank.is_some())
        .map(|x| reveal::RevealEntry {
            team_id: x.team_id,
            name: x.name.clone(),
            project: x.project.clone(),
            rank: x.rank.unwrap_or(0) as i64,
            score: x.score.unwrap_or(0.0),
            demo: x.demo.unwrap_or(0.0),
            entry: if r.include_entry { x.entry } else { None },
            n: x.n as i64,
        })
        .collect();
    let order = ev.final_order_ids();
    let (entries, manual) = reveal::apply_final_order(by_score, order.as_deref());
    Ok(RevealSnapshot {
        created_at: now_ms(),
        entries,
        max_total: r.max_total,
        top: reveal::clamp_top(ev.reveal_top as i64),
        batch: reveal::clamp_batch(ev.reveal_batch as i64),
        manual,
    })
}

pub async fn reveal_admin(pool: &PgPool, ev: &EventRow) -> DbResult<RevealAdmin> {
    let snap = ev.snapshot();
    let steps = snap
        .as_ref()
        .map(|s| reveal::steps(&s.entries, s.top, s.batch))
        .unwrap_or_default();
    let step = (ev.reveal_step.max(0) as usize).min(steps.len());
    let next = match (&snap, steps.get(step)) {
        (Some(s), Some(st)) => Some(RevealStepInfo {
            kind: match st.kind {
                reveal::StepKind::Suspense => "suspense".into(),
                reveal::StepKind::Reveal => "reveal".into(),
            },
            rank: s.entries[st.index].rank,
            names: st
                .indices
                .iter()
                .map(|i| s.entries[*i].name.clone())
                .collect(),
        }),
        _ => None,
    };
    let fresh = make_snapshot(pool, ev).await?;
    let sig = |s: &RevealSnapshot| {
        s.entries
            .iter()
            .map(|e| (e.team_id, e.rank, (e.score * 100.0) as i64, e.n))
            .collect::<Vec<_>>()
    };
    let stale = snap
        .as_ref()
        .map(|s| sig(s) != sig(&fresh))
        .unwrap_or(false);
    Ok(RevealAdmin {
        enabled: ev.reveal_enabled,
        step,
        steps_total: steps.len(),
        next,
        snapshot_at: snap.as_ref().map(|s| s.created_at),
        entries: snap.map(|s| s.entries).unwrap_or_default(),
        stale,
        public: reveal_public(ev),
    })
}

pub async fn save_timer(pool: &PgPool, event: i64, t: &TimerState) -> DbResult<()> {
    sqlx::query(
        "update dd_events set timer_visible = $2, timer_running = $3, timer_offset_sec = $4,
                timer_anchor_at = $5, live_at = $6 where id = $1",
    )
    .bind(event)
    .bind(t.visible)
    .bind(t.running)
    .bind(t.offset_sec)
    .bind(t.anchor_at)
    .bind(now_ms())
    .execute(pool)
    .await?;
    Ok(())
}

/// Creates the DemoDay of a programme with the default rubric (idempotent).
pub async fn ensure_event(pool: &PgPool, org: i64, program: i64, name: &str) -> DbResult<i64> {
    if let Some((id,)) =
        sqlx::query_as::<_, (i64,)>("select id from dd_events where program_id = $1")
            .bind(program)
            .fetch_optional(pool)
            .await?
    {
        return Ok(id);
    }
    let mut tx = pool.begin().await?;
    let (id,): (i64,) = sqlx::query_as(
        "insert into dd_events (org_id, program_id, name, date, created_at)
         values ($1, $2, $3, to_char(now(), 'YYYY-MM-DD'), $4)
         on conflict (program_id) do update set name = dd_events.name returning id",
    )
    .bind(org)
    .bind(program)
    .bind(name)
    .bind(now_ms())
    .fetch_one(&mut *tx)
    .await?;
    let (n,): (i64,) = sqlx::query_as("select count(*) from dd_criteria where event_id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if n == 0 {
        for (i, (key, name, max, desc)) in scoring::default_criteria().into_iter().enumerate() {
            sqlx::query(
                "insert into dd_criteria (org_id, event_id, key, name, description, max_score, order_index)
                 values ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(org)
            .bind(id)
            .bind(key)
            .bind(name)
            .bind(desc)
            .bind(max as i32)
            .bind(i as i32)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(id)
}

/// Team file name inside DATA_DIR (relative); keeps uploads per org.
pub fn upload_rel(org: i64, ext: &str) -> String {
    format!("uploads/{org}/dd/{}.{ext}", uuid::Uuid::new_v4().simple())
}

/// Team code: 12 characters A-Z0-9 (no ambiguous ones), shown as XXXX-XXXX-XXXX.
pub fn new_team_code() -> String {
    app::ssr::auth::random_code(12)
}

pub fn pretty_code(c: &str) -> String {
    c.as_bytes()
        .chunks(4)
        .map(|b| String::from_utf8_lossy(b).to_string())
        .collect::<Vec<_>>()
        .join("-")
}

/// Accepts `/t/ABCD-EFGH-JKMN`, `abcd efgh jkmn` or the bare code.
pub fn normalize_team_code(input: &str) -> Option<String> {
    let s = input.trim().trim_end_matches('/');
    let s = s.rsplit("/t/").next().unwrap_or(s);
    let c: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase();
    (c.len() == 12 && c.chars().all(|ch| ch.is_ascii_alphanumeric())).then_some(c)
}

/// Same hash namespace as the old app, so team links of an imported event keep working.
pub fn team_code_hash(code: &str) -> String {
    app::ssr::auth::token_hash(&format!("team:{code}"))
}

pub fn juror_pick_hash(code: &str) -> String {
    app::ssr::auth::token_hash(&format!("juror-pick:{code}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn team_codes() {
        let c = new_team_code();
        assert_eq!(c.len(), 12);
        let p = pretty_code(&c);
        assert_eq!(p.len(), 14);
        assert_eq!(normalize_team_code(&p).as_deref(), Some(c.as_str()));
        assert_eq!(
            normalize_team_code("https://munsif.im/t/abcd-efgh-jkmn/").as_deref(),
            Some("ABCDEFGHJKMN")
        );
        assert_eq!(normalize_team_code("abc"), None);
        assert_eq!(team_code_hash("X").len(), 64);
    }

    #[test]
    fn values_roundtrip() {
        let v = serde_json::json!({"a": 3, "b": "x", "c": 7.5});
        let m = values_of(&v);
        assert_eq!(m["a"], 3.0);
        assert!(m["b"].is_nan());
        let back = values_json(&m);
        assert_eq!(back["a"], serde_json::json!(3));
        assert_eq!(back["c"], serde_json::json!(7.5));
    }
}
