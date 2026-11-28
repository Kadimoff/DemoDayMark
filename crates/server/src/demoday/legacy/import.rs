//! Import of a DemoDayMark SQLite file.
//!
//! Safety:
//! - the source file is never opened in place: a temp copy is upgraded to the
//!   last legacy schema (v16) with the ported migrations and read from there;
//! - `pg_dump` of the target database before anything is written (unless dry run
//!   or `--no-backup`);
//! - one PostgreSQL transaction for the whole file; after writing, the final
//!   ranking of every imported event is computed again from PostgreSQL and
//!   compared with the ranking computed from the source: any mismatch rolls
//!   everything back;
//! - idempotent: a ledger (`dd_legacy_imports`) keyed by the file's sha256 and
//!   the source org/event, plus a content key (same programme from another
//!   backup file of the same database).

use super::migrate;
use crate::demoday::repo::{self, values_json, values_of};
use domain::demoday::reveal::{self, RevealEntry, RevealSnapshot};
use domain::demoday::scoring::{self, Criterion, Results, ScoreJuror, ScoreRow, ScoreTeam};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub type Res<T> = Result<T, String>;

fn e<E: std::fmt::Display>(ctx: &'static str) -> impl Fn(E) -> String {
    move |err| format!("{ctx}: {err}")
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// legacy org slug -> target org slug
    pub org_map: HashMap<String, String>,
    pub dry_run: bool,
    /// Directory with the old app's `uploads` (files are copied into DATA_DIR).
    pub uploads: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub backup: bool,
    /// Import even when the same content was imported from another file.
    pub force: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RankLine {
    pub name: String,
    pub rank: Option<u32>,
    pub score: Option<f64>,
    pub demo: Option<f64>,
    pub entry: Option<f64>,
    pub n: u32,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct EventReport {
    pub source_org: String,
    pub source_event_id: i64,
    pub name: String,
    pub status: String,
    pub target_org: String,
    pub program_id: Option<i64>,
    pub skipped: Option<String>,
    pub teams: usize,
    pub jurors: usize,
    pub criteria: usize,
    pub scores: usize,
    pub history: usize,
    pub ops: usize,
    pub files: usize,
    pub files_copied: usize,
    pub files_missing: usize,
    pub team_links: usize,
    pub ranking: Vec<RankLine>,
    pub ranking_equal: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Report {
    pub file: String,
    pub sha256: String,
    pub source_schema: i64,
    pub dry_run: bool,
    pub backup: Option<String>,
    pub orgs_created: Vec<String>,
    pub coordinators: Vec<String>,
    pub warnings: Vec<String>,
    pub events: Vec<EventReport>,
    pub committed: bool,
}

/// A temp copy of the source, upgraded to v16. Deleted on drop.
struct Copy {
    path: PathBuf,
    conn: Option<Connection>,
}

impl Drop for Copy {
    fn drop(&mut self) {
        self.conn.take();
        for s in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{s}", self.path.display()));
        }
    }
}

fn open_copy(src: &Path) -> Res<(Copy, i64, String)> {
    let bytes = std::fs::read(src).map_err(e("read source"))?;
    let sha = hex::encode(Sha256::digest(&bytes));
    let tmp = std::env::temp_dir().join(format!(
        "munsifim-legacy-{}-{}.db",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::write(&tmp, &bytes).map_err(e("copy source"))?;
    let wal = PathBuf::from(format!("{}-wal", src.display()));
    if wal.exists() {
        std::fs::copy(&wal, format!("{}-wal", tmp.display())).map_err(e("copy wal"))?;
    }
    let mut c = Copy {
        path: tmp.clone(),
        conn: None,
    };
    let conn = Connection::open(&tmp).map_err(e("open copy"))?;
    let ok: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(e("quick_check"))?;
    if ok != "ok" {
        return Err(format!("source database is damaged: {ok}"));
    }
    let has_scores: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE name = 'scores'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(e("schema"))?;
    if has_scores.is_none() {
        return Err("not a munsif.im (DemoDayMark) database".into());
    }
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(e("user_version"))?;
    if v > migrate::SCHEMA_VERSION {
        return Err(format!(
            "source schema v{v} is newer than this importer (v{})",
            migrate::SCHEMA_VERSION
        ));
    }
    let from = migrate::upgrade(&conn).map_err(e("upgrade copy"))?;
    c.conn = Some(conn);
    Ok((c, from, sha))
}

// ---------- source model ----------

#[derive(Debug, Clone)]
struct SrcOrg {
    id: i64,
    slug: String,
    name: String,
    active: bool,
}

#[derive(Debug, Clone)]
struct SrcUser {
    username: String,
    display_name: String,
    password_hash: String,
    active: bool,
    is_root: bool,
}

#[derive(Debug, Clone)]
struct SrcEvent {
    id: i64,
    name: String,
    status: String,
    created_at: i64,
    s: Map<String, Value>,
}

#[derive(Debug, Clone)]
struct SrcTeam {
    id: i64,
    order_index: i64,
    name: String,
    project: String,
    active: bool,
    entry_score: Option<f64>,
    members: Value,
    site_url: String,
    extend_until: Option<i64>,
}

#[derive(Debug, Clone)]
struct SrcJuror {
    id: i64,
    username: String,
    display_name: String,
    active: bool,
    created_at: i64,
    claimed_at: Option<i64>,
}

#[derive(Debug, Clone)]
struct SrcScore {
    juror_id: i64,
    team_id: i64,
    values: Value,
    note: String,
    tags: Value,
    created_at: i64,
    updated_at: i64,
}

#[derive(Debug, Clone)]
struct SrcData {
    teams: Vec<SrcTeam>,
    criteria: Vec<Criterion>,
    jurors: Vec<SrcJuror>,
    scores: Vec<SrcScore>,
}

fn sb(s: &Map<String, Value>, k: &str, d: bool) -> bool {
    match s.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|x| x != 0.0).unwrap_or(d),
        _ => d,
    }
}
fn si(s: &Map<String, Value>, k: &str, d: i64) -> i64 {
    s.get(k)
        .and_then(|v| v.as_f64())
        .map(|x| x as i64)
        .unwrap_or(d)
}
fn soi(s: &Map<String, Value>, k: &str) -> Option<i64> {
    s.get(k).and_then(|v| v.as_f64()).map(|x| x as i64)
}
fn sf(s: &Map<String, Value>, k: &str, d: f64) -> f64 {
    s.get(k).and_then(|v| v.as_f64()).unwrap_or(d)
}
fn ss(s: &Map<String, Value>, k: &str) -> String {
    s.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}
fn json_text(s: &Map<String, Value>, k: &str) -> Option<Value> {
    s.get(k)
        .and_then(|v| v.as_str())
        .and_then(|t| serde_json::from_str(t).ok())
}

fn row_map(conn: &Connection, sql: &str, org: i64) -> rusqlite::Result<Option<Map<String, Value>>> {
    let mut st = conn.prepare(sql)?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    st.query_row([org], |r| {
        let mut m = Map::new();
        for (i, n) in names.iter().enumerate() {
            let v = match r.get_ref(i)? {
                rusqlite::types::ValueRef::Null => Value::Null,
                rusqlite::types::ValueRef::Integer(x) => Value::from(x),
                rusqlite::types::ValueRef::Real(x) => json!(x),
                rusqlite::types::ValueRef::Text(t) => {
                    Value::from(String::from_utf8_lossy(t).to_string())
                }
                rusqlite::types::ValueRef::Blob(_) => Value::Null,
            };
            m.insert(n.clone(), v);
        }
        Ok(m)
    })
    .optional()
}

fn orgs(conn: &Connection) -> rusqlite::Result<Vec<SrcOrg>> {
    conn.prepare("SELECT id, slug, name, active FROM orgs ORDER BY id")?
        .query_map([], |r| {
            Ok(SrcOrg {
                id: r.get(0)?,
                slug: r.get(1)?,
                name: r.get(2)?,
                active: r.get::<_, i64>(3)? != 0,
            })
        })?
        .collect()
}

fn admins(conn: &Connection, org: i64) -> rusqlite::Result<Vec<SrcUser>> {
    conn.prepare(
        "SELECT username, display_name, password_hash, active, is_root FROM users WHERE role = 'admin' AND org_id = ? ORDER BY id",
    )?
    .query_map([org], |r| {
        Ok(SrcUser {
            username: r.get(0)?,
            display_name: r.get(1)?,
            password_hash: r.get(2)?,
            active: r.get::<_, i64>(3)? != 0,
            is_root: r.get::<_, i64>(4)? != 0,
        })
    })?
    .collect()
}

fn events(conn: &Connection, org: i64) -> rusqlite::Result<Vec<SrcEvent>> {
    let rows: Vec<(i64, String, String, i64, Option<String>)> = conn
        .prepare("SELECT id, name, status, created_at, settings_json FROM events WHERE org_id = ? ORDER BY id")?
        .query_map([org], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let live = row_map(conn, "SELECT * FROM event WHERE org_id = ?", org)?;
    let mut out = Vec::new();
    for (id, name, status, created_at, settings) in rows {
        let archived = status == "archived";
        let s = if archived {
            settings
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default()
        } else {
            live.clone().unwrap_or_default()
        };
        let display = migrate::brand_name(
            &ss(&s, "name"),
            s.get("product")
                .and_then(|v| v.as_str())
                .unwrap_or("Hakaton"),
        );
        let name = if archived && !name.trim().is_empty() {
            name
        } else {
            display
        };
        out.push(SrcEvent {
            id,
            name,
            status,
            created_at,
            s,
        });
    }
    Ok(out)
}

fn load_event(conn: &Connection, org: i64, ev: i64) -> rusqlite::Result<SrcData> {
    let teams = conn
        .prepare(
            "SELECT id, order_index, name, project, active, entry_score, members_json, site_url, extend_until
               FROM teams WHERE org_id = ? AND event_id = ? ORDER BY order_index, id",
        )?
        .query_map(params![org, ev], |r| {
            Ok(SrcTeam {
                id: r.get(0)?,
                order_index: r.get(1)?,
                name: r.get(2)?,
                project: r.get(3)?,
                active: r.get::<_, i64>(4)? != 0,
                entry_score: r.get(5)?,
                members: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or(json!([])),
                site_url: r.get(7)?,
                extend_until: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let criteria = conn
        .prepare(
            "SELECT id, key, name, description, max_score, order_index FROM criteria WHERE org_id = ? AND event_id = ?
              ORDER BY order_index, id",
        )?
        .query_map(params![org, ev], |r| {
            Ok(Criterion {
                id: r.get(0)?,
                key: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
                max_score: r.get(4)?,
                order_index: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let jurors = conn
        .prepare(
            "SELECT u.id, u.username, u.display_name, u.active, u.created_at,
                    (SELECT MIN(used_at) FROM juror_invites i WHERE i.user_id = u.id AND i.used_at IS NOT NULL)
               FROM users u WHERE u.role = 'juror' AND u.org_id = ? AND u.event_id = ? ORDER BY u.id",
        )?
        .query_map(params![org, ev], |r| {
            Ok(SrcJuror {
                id: r.get(0)?,
                username: r.get(1)?,
                display_name: r.get(2)?,
                active: r.get::<_, i64>(3)? != 0,
                created_at: r.get(4)?,
                claimed_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let scores = conn
        .prepare(
            "SELECT juror_id, team_id, values_json, note, tags_json, created_at, updated_at FROM scores
              WHERE org_id = ? AND event_id = ? ORDER BY id",
        )?
        .query_map(params![org, ev], |r| {
            Ok(SrcScore {
                juror_id: r.get(0)?,
                team_id: r.get(1)?,
                values: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or(json!({})),
                note: r.get(3)?,
                tags: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(json!([])),
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SrcData {
        teams,
        criteria,
        jurors,
        scores,
    })
}

/// The ranking exactly as the old app computes it (`adminResults`): every juror of
/// the event, the event's (or the archived copy's) include-entry setting and entry max.
fn source_results(d: &SrcData, include_entry: bool, entry_max: f64) -> Results {
    let teams: Vec<ScoreTeam> = d
        .teams
        .iter()
        .map(|t| ScoreTeam {
            id: t.id,
            name: t.name.clone(),
            project: t.project.clone(),
            order_index: t.order_index,
            active: t.active,
            entry_score: t.entry_score,
        })
        .collect();
    let jurors: Vec<ScoreJuror> = d
        .jurors
        .iter()
        .map(|j| ScoreJuror {
            id: j.id,
            name: j.display_name.clone(),
            active: j.active,
        })
        .collect();
    let scores: Vec<ScoreRow> = d
        .scores
        .iter()
        .map(|s| ScoreRow {
            juror_id: s.juror_id,
            team_id: s.team_id,
            values: values_of(&s.values),
        })
        .collect();
    scoring::compute_results(&scoring::ResultsInput {
        teams: &teams,
        jurors: &jurors,
        criteria: &d.criteria,
        scores: &scores,
        min_jurors_for_rank: 3,
        include_entry,
        entry_max,
    })
}

pub fn rank_lines(r: &Results) -> Vec<RankLine> {
    r.ranking
        .iter()
        .map(|t| RankLine {
            name: t.name.clone(),
            rank: t.rank,
            score: t.score,
            demo: t.demo,
            entry: t.entry,
            n: t.n,
        })
        .collect()
}

fn content_key(d: &SrcData, conn: &Connection, org: i64, ev: i64) -> String {
    let mut teams: Vec<&str> = d.teams.iter().map(|t| t.name.as_str()).collect();
    teams.sort();
    let mut jurors: Vec<&str> = d.jurors.iter().map(|j| j.display_name.as_str()).collect();
    jurors.sort();
    let first = |sql: &str| -> i64 {
        conn.query_row(sql, params![org, ev], |r| r.get::<_, Option<i64>>(0))
            .ok()
            .flatten()
            .unwrap_or(0)
    };
    let k = json!({
        "teams": teams, "jurors": jurors,
        "firstHistory": first("SELECT MIN(created_at) FROM score_history WHERE org_id = ? AND event_id = ?"),
        "firstScore": first("SELECT MIN(created_at) FROM scores WHERE org_id = ? AND event_id = ?"),
    });
    hex::encode(Sha256::digest(k.to_string().as_bytes()))[..32].to_string()
}

/// Legacy reveal snapshot (camelCase, old `avg` field) with team ids mapped.
fn map_snapshot(v: &Value, ids: &HashMap<i64, i64>) -> Option<RevealSnapshot> {
    let o = v.as_object()?;
    let entries = o.get("entries")?.as_array()?;
    let num = |e: &Map<String, Value>, k: &str| e.get(k).and_then(|x| x.as_f64());
    Some(RevealSnapshot {
        created_at: o.get("createdAt").and_then(|x| x.as_f64()).unwrap_or(0.0) as i64,
        max_total: o.get("maxTotal").and_then(|x| x.as_f64()).unwrap_or(100.0),
        top: reveal::clamp_top(o.get("top").and_then(|x| x.as_f64()).unwrap_or(3.0).round() as i64),
        batch: reveal::clamp_batch(
            o.get("batch")
                .and_then(|x| x.as_f64())
                .unwrap_or(1.0)
                .round() as i64,
        ),
        manual: o.get("manual").and_then(|x| x.as_bool()).unwrap_or(false),
        entries: entries
            .iter()
            .filter_map(|e| e.as_object())
            .map(|e| {
                let tid = num(e, "teamId").unwrap_or(0.0) as i64;
                RevealEntry {
                    team_id: ids.get(&tid).copied().unwrap_or(0),
                    name: e
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    project: e
                        .get("project")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    rank: num(e, "rank").unwrap_or(0.0) as i64,
                    score: num(e, "score").or_else(|| num(e, "avg")).unwrap_or(0.0),
                    demo: num(e, "demo").or_else(|| num(e, "avg")).unwrap_or(0.0),
                    entry: num(e, "entry"),
                    n: num(e, "n").unwrap_or(0.0) as i64,
                }
            })
            .collect(),
    })
}

/// Argon2id PHC hashes of the old app (@node-rs/argon2) verify with the `argon2` crate.
pub fn keep_hash(h: &str) -> bool {
    h.starts_with("$argon2") && argon2::password_hash::PasswordHash::new(h).is_ok()
}

// ---------- PostgreSQL side ----------

async fn ensure_org(
    tx: &mut PgConnection,
    slug: &str,
    name: &str,
    active: bool,
    created: &mut Vec<String>,
) -> Res<i64> {
    if let Some((id,)) =
        sqlx::query_as::<_, (i64,)>("select id from orgs where lower(slug) = lower($1)")
            .bind(slug)
            .fetch_optional(&mut *tx)
            .await
            .map_err(e("org lookup"))?
    {
        return Ok(id);
    }
    let (id,): (i64,) =
        sqlx::query_as("insert into orgs (slug, name, active) values ($1, $2, $3) returning id")
            .bind(slug)
            .bind(name)
            .bind(active)
            .fetch_one(&mut *tx)
            .await
            .map_err(e("org insert"))?;
    created.push(slug.to_string());
    Ok(id)
}

async fn import_coordinator(
    tx: &mut PgConnection,
    org: i64,
    slug: &str,
    u: &SrcUser,
    rep: &mut Report,
) -> Res<()> {
    let existing: Option<(i64, Option<i64>, String)> =
        sqlx::query_as("select id, org_id, role from users where lower(username) = lower($1)")
            .bind(&u.username)
            .fetch_optional(&mut *tx)
            .await
            .map_err(e("user lookup"))?;
    let mut username = u.username.clone();
    if let Some((_, o, role)) = existing {
        if o == Some(org) && role == "coordinator" {
            rep.coordinators.push(format!("{username} (exists)"));
            return Ok(());
        }
        username = format!("{}-{}", u.username, slug);
        let again: Option<(i64, Option<i64>, String)> =
            sqlx::query_as("select id, org_id, role from users where lower(username) = lower($1)")
                .bind(&username)
                .fetch_optional(&mut *tx)
                .await
                .map_err(e("user lookup"))?;
        if let Some((_, o, role)) = again {
            if o == Some(org) && role == "coordinator" {
                rep.coordinators.push(format!("{username} (exists)"));
            } else {
                rep.warnings.push(format!(
                    "coordinator {} skipped: username taken",
                    u.username
                ));
            }
            return Ok(());
        }
        rep.warnings.push(format!(
            "coordinator {} imported as {username} (name taken)",
            u.username
        ));
    }
    let keep = keep_hash(&u.password_hash);
    let full_name = if u.display_name.trim().is_empty() {
        u.username.clone()
    } else {
        u.display_name.clone()
    };
    sqlx::query(
        "insert into users (org_id, username, full_name, password_hash, role, active) values ($1, $2, $3, $4, 'coordinator', $5)",
    )
    .bind(org)
    .bind(&username)
    .bind(full_name)
    .bind(if keep { u.password_hash.as_str() } else { "!reset" })
    .bind(u.active)
    .execute(&mut *tx)
    .await
    .map_err(e("user insert"))?;
    rep.coordinators.push(format!(
        "{username}{}{}",
        if u.is_root { " (old root)" } else { "" },
        if keep { "" } else { " (password reset needed)" }
    ));
    Ok(())
}

async fn pg_results(
    tx: &mut PgConnection,
    event: i64,
    include_entry: bool,
    entry_max: f64,
) -> Res<(Results, [i64; 5])> {
    let teams: Vec<(i64, String, String, i32, bool, Option<f64>)> = sqlx::query_as(
        "select id, name, project, order_index, active, entry_score from dd_teams where event_id = $1 order by order_index, id",
    )
    .bind(event)
    .fetch_all(&mut *tx)
    .await
    .map_err(e("verify teams"))?;
    let crit: Vec<(i64, String, String, i32, i32)> = sqlx::query_as(
        "select id, key, name, max_score, order_index from dd_criteria where event_id = $1 order by order_index, id",
    )
    .bind(event)
    .fetch_all(&mut *tx)
    .await
    .map_err(e("verify criteria"))?;
    let jur: Vec<(i64, String, bool)> = sqlx::query_as(
        "select id, display_name, active from dd_jurors where event_id = $1 order by id",
    )
    .bind(event)
    .fetch_all(&mut *tx)
    .await
    .map_err(e("verify jurors"))?;
    let sc: Vec<(i64, i64, Value)> = sqlx::query_as(
        "select juror_id, team_id, vals from dd_scores where event_id = $1 order by id",
    )
    .bind(event)
    .fetch_all(&mut *tx)
    .await
    .map_err(e("verify scores"))?;
    let (hist,): (i64,) =
        sqlx::query_as("select count(*) from dd_score_history where event_id = $1")
            .bind(event)
            .fetch_one(&mut *tx)
            .await
            .map_err(e("verify history"))?;
    let st: Vec<ScoreTeam> = teams
        .iter()
        .map(|t| ScoreTeam {
            id: t.0,
            name: t.1.clone(),
            project: t.2.clone(),
            order_index: t.3 as i64,
            active: t.4,
            entry_score: t.5,
        })
        .collect();
    let criteria: Vec<Criterion> = crit
        .iter()
        .map(|c| Criterion {
            id: c.0,
            key: c.1.clone(),
            name: c.2.clone(),
            description: String::new(),
            max_score: c.3 as i64,
            order_index: c.4 as i64,
        })
        .collect();
    let sj: Vec<ScoreJuror> = jur
        .iter()
        .map(|j| ScoreJuror {
            id: j.0,
            name: j.1.clone(),
            active: j.2,
        })
        .collect();
    let rows: Vec<ScoreRow> = sc
        .iter()
        .map(|s| ScoreRow {
            juror_id: s.0,
            team_id: s.1,
            values: values_of(&s.2),
        })
        .collect();
    let r = scoring::compute_results(&scoring::ResultsInput {
        teams: &st,
        jurors: &sj,
        criteria: &criteria,
        scores: &rows,
        min_jurors_for_rank: 3,
        include_entry,
        entry_max,
    });
    Ok((
        r,
        [
            teams.len() as i64,
            jur.len() as i64,
            crit.len() as i64,
            sc.len() as i64,
            hist,
        ],
    ))
}

fn pg_dump(data_dir: &Path) -> Res<String> {
    let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set".to_string())?;
    let bin = std::env::var("PG_DUMP")
        .ok()
        .or_else(|| std::env::var("PG_BIN").ok().map(|b| format!("{b}/pg_dump")))
        .unwrap_or_else(|| "pg_dump".into());
    let dir = data_dir.join("backups");
    std::fs::create_dir_all(&dir).map_err(e("backup dir"))?;
    let file = dir.join(format!(
        "pre-import-{}.sql",
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    ));
    let st = std::process::Command::new(&bin)
        .arg("--no-owner")
        .arg("-f")
        .arg(&file)
        .arg(&url)
        .status()
        .map_err(|err| format!("pg_dump ({bin}): {err}"))?;
    if !st.success() {
        return Err(format!("pg_dump failed ({st}); nothing imported"));
    }
    Ok(file.display().to_string())
}

/// Imports every event of the source file. On any error or verification mismatch
/// nothing is written (one transaction) and copied files are removed again.
pub async fn import(pool: &PgPool, src: &Path, opt: &Options) -> Res<Report> {
    let (copy, schema, sha) = open_copy(src)?;
    let conn = copy.conn.as_ref().ok_or("copy not open")?;
    let mut rep = Report {
        file: src.display().to_string(),
        sha256: sha.clone(),
        source_schema: schema,
        dry_run: opt.dry_run,
        ..Default::default()
    };
    if opt.backup && !opt.dry_run {
        rep.backup = Some(pg_dump(&opt.data_dir)?);
    }
    let mut copied: Vec<PathBuf> = Vec::new();
    let result = run(pool, conn, opt, &sha, &mut rep, &mut copied).await;
    if result.is_err() || opt.dry_run {
        for f in &copied {
            let _ = std::fs::remove_file(f);
        }
    }
    result.map(|_| rep)
}

type HistRow = (
    String,
    Option<i64>,
    String,
    Option<i64>,
    String,
    String,
    Option<f64>,
    String,
    String,
    String,
    Option<i64>,
    i64,
);
type OpRow = (
    String,
    i64,
    Option<i64>,
    String,
    i64,
    String,
    String,
    String,
    String,
    Option<String>,
    i64,
    Option<i64>,
    i64,
    i64,
);
type FileSrc = (
    i64,
    String,
    String,
    Option<String>,
    String,
    String,
    i64,
    Option<i64>,
    Option<String>,
    i64,
    String,
    i64,
);

async fn run(
    pool: &PgPool,
    conn: &Connection,
    opt: &Options,
    sha: &str,
    rep: &mut Report,
    copied: &mut Vec<PathBuf>,
) -> Res<()> {
    let mut tx = pool.begin().await.map_err(e("begin"))?;
    let now = repo::now_ms();
    for o in orgs(conn).map_err(e("read orgs"))? {
        let evs = events(conn, o.id).map_err(e("read events"))?;
        let target_slug = opt
            .org_map
            .get(&o.slug)
            .cloned()
            .unwrap_or_else(|| o.slug.clone());
        let has_data = evs.iter().any(|ev| {
            load_event(conn, o.id, ev.id)
                .map(|d| !d.teams.is_empty() || !d.scores.is_empty())
                .unwrap_or(false)
        });
        if !has_data {
            rep.warnings
                .push(format!("org {} has no teams or scores: skipped", o.slug));
            continue;
        }
        let org_id = ensure_org(
            &mut tx,
            &target_slug,
            &o.name,
            o.active,
            &mut rep.orgs_created,
        )
        .await?;
        for u in admins(conn, o.id).map_err(e("read users"))? {
            import_coordinator(&mut tx, org_id, &target_slug, &u, rep).await?;
        }
        for ev in evs {
            let d = load_event(conn, o.id, ev.id).map_err(e("read event"))?;
            let s = &ev.s;
            let include_entry = sb(s, "include_entry", true);
            let entry_max = sf(s, "entry_max", 50.0);
            let src = source_results(&d, include_entry, entry_max);
            let mut er = EventReport {
                source_org: o.slug.clone(),
                source_event_id: ev.id,
                name: ev.name.clone(),
                status: ev.status.clone(),
                target_org: target_slug.clone(),
                ranking: rank_lines(&src),
                ..Default::default()
            };
            if d.teams.is_empty() && d.scores.is_empty() {
                er.skipped = Some("empty".into());
                rep.events.push(er);
                continue;
            }
            let done: Option<(i64,)> = sqlx::query_as(
                "select program_id from dd_legacy_imports where source_sha256 = $1 and source_org_id = $2 and source_event_id = $3",
            )
            .bind(sha)
            .bind(o.id)
            .bind(ev.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(e("ledger"))?;
            if let Some((p,)) = done {
                er.skipped = Some("already imported".into());
                er.program_id = Some(p);
                er.ranking_equal = true;
                rep.events.push(er);
                continue;
            }
            let ckey = content_key(&d, conn, o.id, ev.id);
            if !opt.force {
                let same: Option<(i64,)> = sqlx::query_as(
                    "select program_id from dd_legacy_imports where org_id = $1 and stats->>'content_key' = $2",
                )
                .bind(org_id)
                .bind(&ckey)
                .fetch_optional(&mut *tx)
                .await
                .map_err(e("ledger"))?;
                if let Some((p,)) = same {
                    er.skipped = Some("same programme already imported from another file".into());
                    er.program_id = Some(p);
                    er.ranking_equal = true;
                    rep.events.push(er);
                    continue;
                }
            }
            let archived = ev.status == "archived";
            let (program,): (i64,) = sqlx::query_as(
                "insert into programs (org_id, name, kind, status, created_at)
                 values ($1, $2, 'hackathon', $3, to_timestamp($4::double precision / 1000)) returning id",
            )
            .bind(org_id)
            .bind(&ev.name)
            .bind(if archived { "archived" } else { "active" })
            .bind(ev.created_at as f64)
            .fetch_one(&mut *tx)
            .await
            .map_err(e("program insert"))?;
            er.program_id = Some(program);
            let tags = json_text(s, "feedback_tags_json").unwrap_or_else(|| {
                json!([
                    "Güclü texnologiya",
                    "Güclü komanda",
                    "Yüksək B2B potensialı",
                    "Aydın gəlir modeli",
                    "GTM strategiyası qeyri-müəyyən",
                    "Trakşn aydın deyil",
                    "Rəqabət riski"
                ])
            });
            let stage_mode = if ss(s, "stage_mode") == "timer" {
                "timer"
            } else {
                "auto"
            };
            let (event,): (i64,) = sqlx::query_as(
                "insert into dd_events (org_id, program_id, name, date, timer_visible, timer_running, timer_offset_sec,
                    timer_anchor_at, pitch_sec, qa_sec, locked, show_juror_total, include_entry, entry_max, feedback_tags,
                    reveal_enabled, reveal_step, reveal_top, reveal_batch, reveal_hide_scores, upload_deadline,
                    jurors_see_materials, stage_mode, stage_slide, team_slide_control, last5_fx, stage_sound, created_at)
                 values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21,
                         $22, $23, $24, $25, $26, $27, $28) returning id",
            )
            .bind(org_id)
            .bind(program)
            .bind(&ev.name)
            .bind(ss(s, "date"))
            .bind(sb(s, "timer_visible", false))
            .bind(sb(s, "timer_running", false) && !archived)
            .bind(sf(s, "timer_offset_sec", 0.0))
            .bind(soi(s, "timer_anchor_at"))
            .bind(si(s, "pitch_sec", 180).clamp(10, 3600) as i32)
            .bind(si(s, "qa_sec", 120).clamp(0, 3600) as i32)
            .bind(sb(s, "locked", false))
            .bind(sb(s, "show_juror_total", false))
            .bind(include_entry)
            .bind(entry_max)
            .bind(tags)
            .bind(sb(s, "reveal_enabled", false))
            .bind(si(s, "reveal_step", 0) as i32)
            .bind(reveal::clamp_top(si(s, "reveal_top", 3)) as i32)
            .bind(reveal::clamp_batch(si(s, "reveal_batch", 1)) as i32)
            .bind(sb(s, "reveal_hide_scores", false))
            .bind(soi(s, "upload_deadline"))
            .bind(sb(s, "jurors_see_materials", true))
            .bind(stage_mode)
            .bind(si(s, "stage_slide", 1).max(1) as i32)
            .bind(sb(s, "team_slide_control", true))
            .bind(sb(s, "last5_fx", true))
            .bind(sb(s, "stage_sound", true))
            .bind(ev.created_at)
            .fetch_one(&mut *tx)
            .await
            .map_err(e("event insert"))?;
            for c in &d.criteria {
                sqlx::query(
                    "insert into dd_criteria (org_id, event_id, key, name, description, max_score, order_index)
                     values ($1, $2, $3, $4, $5, $6, $7)",
                )
                .bind(org_id)
                .bind(event)
                .bind(&c.key)
                .bind(&c.name)
                .bind(&c.description)
                .bind(c.max_score.clamp(1, 100) as i32)
                .bind(c.order_index as i32)
                .execute(&mut *tx)
                .await
                .map_err(e("criterion insert"))?;
            }
            er.criteria = d.criteria.len();
            // teams in source order (order_index, id) => new ids keep the same tie order
            let mut team_ids: HashMap<i64, i64> = HashMap::new();
            for t in &d.teams {
                let (id,): (i64,) = sqlx::query_as(
                    "insert into dd_teams (org_id, event_id, name, project, order_index, active, entry_score, members, site_url,
                        extend_until, legacy_id, created_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) returning id",
                )
                .bind(org_id)
                .bind(event)
                .bind(&t.name)
                .bind(&t.project)
                .bind(t.order_index as i32)
                .bind(t.active)
                .bind(t.entry_score)
                .bind(&t.members)
                .bind(&t.site_url)
                .bind(t.extend_until)
                .bind(t.id)
                .bind(now)
                .fetch_one(&mut *tx)
                .await
                .map_err(e("team insert"))?;
                team_ids.insert(t.id, id);
            }
            er.teams = d.teams.len();
            // team links keep working for an active event (same hash scheme)
            if !archived {
                let links: Vec<(i64, String)> = conn
                    .prepare(
                        "SELECT team_id, token_hash FROM team_links WHERE org_id = ? AND event_id = ? AND revoked_at IS NULL ORDER BY id",
                    )
                    .and_then(|mut st| {
                        st.query_map(params![o.id, ev.id], |r| Ok((r.get(0)?, r.get(1)?)))?
                            .collect()
                    })
                    .map_err(e("read team links"))?;
                for (t, h) in links {
                    if let Some(nt) = team_ids.get(&t) {
                        let r = sqlx::query(
                            "update dd_teams set code_hash = $2 where id = $1
                               and not exists (select 1 from dd_teams where code_hash = $2)",
                        )
                        .bind(nt)
                        .bind(&h)
                        .execute(&mut *tx)
                        .await
                        .map_err(e("team link"))?;
                        er.team_links += r.rows_affected() as usize;
                    }
                }
            }
            // jurors (QR invites are not carried over: a juror needs a new QR)
            let mut juror_ids: HashMap<i64, i64> = HashMap::new();
            for j in &d.jurors {
                let (id,): (i64,) = sqlx::query_as(
                    "insert into dd_jurors (org_id, event_id, display_name, active, claimed_at, legacy_id, legacy_username, created_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8) returning id",
                )
                .bind(org_id)
                .bind(event)
                .bind(&j.display_name)
                .bind(j.active)
                .bind(j.claimed_at)
                .bind(j.id)
                .bind(&j.username)
                .bind(j.created_at)
                .fetch_one(&mut *tx)
                .await
                .map_err(e("juror insert"))?;
                juror_ids.insert(j.id, id);
            }
            er.jurors = d.jurors.len();
            let mut skipped_scores = 0usize;
            for sc in &d.scores {
                let (Some(j), Some(t)) = (juror_ids.get(&sc.juror_id), team_ids.get(&sc.team_id))
                else {
                    skipped_scores += 1;
                    continue;
                };
                let vals = values_of(&sc.values);
                sqlx::query(
                    "insert into dd_scores (org_id, event_id, juror_id, team_id, vals, total, note, tags, created_at, updated_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
                )
                .bind(org_id)
                .bind(event)
                .bind(j)
                .bind(t)
                .bind(values_json(&vals))
                .bind(scoring::juror_total(&vals, &d.criteria))
                .bind(&sc.note)
                .bind(&sc.tags)
                .bind(sc.created_at)
                .bind(sc.updated_at)
                .execute(&mut *tx)
                .await
                .map_err(e("score insert"))?;
                er.scores += 1;
            }
            if skipped_scores > 0 {
                rep.warnings.push(format!(
                    "event {}: {skipped_scores} score(s) without a juror/team of this event skipped",
                    ev.id
                ));
            }
            let hist: Vec<HistRow> = conn
                .prepare(
                    "SELECT kind, juror_id, juror_name, team_id, team_name, values_json, total, note, tags_json, actor_name, count, created_at
                       FROM score_history WHERE org_id = ? AND event_id = ? ORDER BY id",
                )
                .and_then(|mut st| {
                    st.query_map(params![o.id, ev.id], |r| {
                        Ok((
                            r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?,
                            r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?,
                        ))
                    })?
                    .collect()
                })
                .map_err(e("read history"))?;
            for h in &hist {
                sqlx::query(
                    "insert into dd_score_history (org_id, event_id, kind, juror_id, juror_name, team_id, team_name, vals, total,
                        note, tags, actor_name, count, created_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
                )
                .bind(org_id)
                .bind(event)
                .bind(&h.0)
                .bind(h.1.and_then(|x| juror_ids.get(&x).copied()))
                .bind(&h.2)
                .bind(h.3.and_then(|x| team_ids.get(&x).copied()))
                .bind(&h.4)
                .bind(serde_json::from_str::<Value>(&h.5).unwrap_or(json!([])))
                .bind(h.6)
                .bind(&h.7)
                .bind(serde_json::from_str::<Value>(&h.8).unwrap_or(json!([])))
                .bind(&h.9)
                .bind(h.10.map(|c| c as i32))
                .bind(h.11)
                .execute(&mut *tx)
                .await
                .map_err(e("history insert"))?;
            }
            er.history = hist.len();
            let ops: Vec<OpRow> = conn
                .prepare(
                    "SELECT op_id, juror_id, team_id, status, http_status, error, values_json, note, tags_json, result_json, tries,
                            client_at, created_at, updated_at FROM score_ops WHERE org_id = ? AND event_id = ? ORDER BY id",
                )
                .and_then(|mut st| {
                    st.query_map(params![o.id, ev.id], |r| {
                        Ok((
                            r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?,
                            r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?, r.get(12)?, r.get(13)?,
                        ))
                    })?
                    .collect()
                })
                .map_err(e("read ops"))?;
            for op in &ops {
                let Some(j) = juror_ids.get(&op.1) else {
                    continue;
                };
                sqlx::query(
                    "insert into dd_score_ops (org_id, event_id, juror_id, op_id, team_id, status, http_status, error, vals, note, tags,
                        result, tries, client_at, created_at, updated_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16) on conflict do nothing",
                )
                .bind(org_id)
                .bind(event)
                .bind(j)
                .bind(&op.0)
                .bind(op.2.and_then(|x| team_ids.get(&x).copied()))
                .bind(&op.3)
                .bind(op.4 as i32)
                .bind(&op.5)
                .bind(serde_json::from_str::<Value>(&op.6).unwrap_or(json!({})))
                .bind(&op.7)
                .bind(serde_json::from_str::<Value>(&op.8).unwrap_or(json!([])))
                .bind(op.9.as_deref().and_then(|t| serde_json::from_str::<Value>(t).ok()))
                .bind(op.10 as i32)
                .bind(op.11)
                .bind(op.12)
                .bind(op.13)
                .execute(&mut *tx)
                .await
                .map_err(e("op insert"))?;
                er.ops += 1;
            }
            let files: Vec<FileSrc> = conn
                .prepare(
                    "SELECT team_id, kind, stored, pdf_stored, orig_name, ext, size, pages, conv, active, uploaded_by, created_at
                       FROM team_files WHERE org_id = ? AND event_id = ? ORDER BY id",
                )
                .and_then(|mut st| {
                    st.query_map(params![o.id, ev.id], |r| {
                        Ok((
                            r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?,
                            r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?,
                        ))
                    })?
                    .collect()
                })
                .map_err(e("read files"))?;
            for f in &files {
                let Some(t) = team_ids.get(&f.0) else {
                    continue;
                };
                let mut copy_one = |stored: &str, ext: &str| -> Option<String> {
                    let dir = opt.uploads.as_ref()?;
                    let base = Path::new(stored).file_name()?.to_string_lossy().to_string();
                    let from = dir.join(&base);
                    if !from.is_file() {
                        return None;
                    }
                    let rel = repo::upload_rel(org_id, ext);
                    let to = opt.data_dir.join(&rel);
                    std::fs::create_dir_all(to.parent()?).ok()?;
                    std::fs::copy(&from, &to).ok()?;
                    copied.push(to);
                    Some(rel)
                };
                let main = copy_one(&f.2, &f.5);
                let pdf = f.3.as_deref().and_then(|p| copy_one(p, "pdf"));
                let missing = main.is_none();
                if missing {
                    er.files_missing += 1;
                } else {
                    er.files_copied += 1;
                }
                sqlx::query(
                    "insert into dd_team_files (org_id, event_id, team_id, kind, path, pdf_path, orig_name, ext, size, pages, conv,
                        active, uploaded_by, missing, created_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
                )
                .bind(org_id)
                .bind(event)
                .bind(t)
                .bind(if f.1 == "logo" { "logo" } else { "presentation" })
                .bind(main.unwrap_or_else(|| format!("legacy/{}", f.2)))
                .bind(pdf)
                .bind(&f.4)
                .bind(&f.5)
                .bind(f.6)
                .bind(f.7.map(|p| p as i32))
                .bind(&f.8)
                .bind(f.9 != 0)
                .bind(if f.10 == "admin" { "admin" } else { "team" })
                .bind(missing)
                .bind(f.11)
                .execute(&mut *tx)
                .await
                .map_err(e("file insert"))?;
            }
            er.files = files.len();
            // stage / reveal state with ids mapped
            let snapshot =
                json_text(s, "reveal_snapshot").and_then(|v| map_snapshot(&v, &team_ids));
            let final_order: Option<Vec<i64>> = json_text(s, "final_order_json")
                .and_then(|v| v.as_array().cloned())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_i64())
                        .filter_map(|x| team_ids.get(&x).copied())
                        .collect::<Vec<i64>>()
                })
                .filter(|v| !v.is_empty());
            sqlx::query(
                "update dd_events set current_team_id = $2, reveal_snapshot = $3, final_order = $4 where id = $1",
            )
            .bind(event)
            .bind(soi(s, "current_team_id").and_then(|t| team_ids.get(&t).copied()))
            .bind(snapshot.map(|s| serde_json::to_value(s).unwrap_or(Value::Null)))
            .bind(final_order.map(|v| json!(v)))
            .execute(&mut *tx)
            .await
            .map_err(e("event state"))?;
            // verification: ranking recomputed from PostgreSQL == ranking from the source
            let (dst, counts) = pg_results(&mut tx, event, include_entry, entry_max).await?;
            let a = rank_lines(&src);
            let b = rank_lines(&dst);
            er.ranking_equal = a == b
                && src.done == dst.done
                && src.max_total == dst.max_total
                && counts[0] == d.teams.len() as i64
                && counts[1] == d.jurors.len() as i64
                && counts[2] == d.criteria.len() as i64
                && counts[3] == er.scores as i64
                && counts[4] == er.history as i64;
            if !er.ranking_equal {
                let msg = format!(
                    "verification failed for {} / {} (event {}): source {:?} vs imported {:?}; counts {:?}",
                    o.slug, ev.name, ev.id, a, b, counts
                );
                rep.events.push(er);
                return Err(msg);
            }
            let stats = json!({
                "content_key": ckey, "teams": er.teams, "jurors": er.jurors, "scores": er.scores, "history": er.history,
                "files": er.files, "files_missing": er.files_missing, "name": ev.name,
            });
            sqlx::query(
                "insert into dd_legacy_imports (source_sha256, source_file, source_schema, source_org_id, source_event_id, org_id,
                    program_id, event_id, stats, created_at)
                 values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            )
            .bind(sha)
            .bind(&rep.file)
            .bind(rep.source_schema as i32)
            .bind(o.id)
            .bind(ev.id)
            .bind(org_id)
            .bind(program)
            .bind(event)
            .bind(stats)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(e("ledger insert"))?;
            rep.events.push(er);
        }
    }
    if opt.dry_run {
        tx.rollback().await.map_err(e("rollback"))?;
    } else {
        tx.commit().await.map_err(e("commit"))?;
        rep.committed = true;
    }
    Ok(())
}

/// Human-readable summary of a report.
pub fn summary(r: &Report) -> String {
    let mut s = format!(
        "source {} (schema v{}, sha256 {}){}\n",
        r.file,
        r.source_schema,
        &r.sha256[..12.min(r.sha256.len())],
        if r.dry_run {
            " DRY RUN: nothing written"
        } else {
            ""
        }
    );
    if let Some(b) = &r.backup {
        s.push_str(&format!("backup: {b}\n"));
    }
    if !r.orgs_created.is_empty() {
        s.push_str(&format!("orgs created: {}\n", r.orgs_created.join(", ")));
    }
    if !r.coordinators.is_empty() {
        s.push_str(&format!("coordinators: {}\n", r.coordinators.join(", ")));
    }
    for ev in &r.events {
        s.push_str(&format!(
            "- [{}] {} ({}, {} -> {}): ",
            ev.source_event_id, ev.name, ev.status, ev.source_org, ev.target_org
        ));
        match &ev.skipped {
            Some(why) => s.push_str(&format!("skipped ({why})\n")),
            None => s.push_str(&format!(
                "teams {}, jurors {}, criteria {}, scores {}, history {}, ops {}, files {} (copied {}, missing {}), team links {}, ranking {}\n",
                ev.teams, ev.jurors, ev.criteria, ev.scores, ev.history, ev.ops, ev.files, ev.files_copied,
                ev.files_missing, ev.team_links, if ev.ranking_equal { "EQUAL" } else { "MISMATCH" }
            )),
        }
        for l in ev.ranking.iter().take(3) {
            s.push_str(&format!(
                "    {}. {} {}\n",
                l.rank.map(|x| x.to_string()).unwrap_or_else(|| "-".into()),
                l.name,
                scoring::fmt2(l.score)
            ));
        }
    }
    for w in &r.warnings {
        s.push_str(&format!("warning: {w}\n"));
    }
    s.push_str(if r.committed {
        "committed\n"
    } else {
        "not committed\n"
    });
    s
}

/// Aggregate report without names or scores (safe for logs): totals and the
/// ranking check per programme by position.
pub fn summary_counts(r: &Report) -> String {
    let done: Vec<&EventReport> = r.events.iter().filter(|e| e.skipped.is_none()).collect();
    let skipped = r.events.len() - done.len();
    let sum = |f: fn(&EventReport) -> usize| done.iter().map(|e| f(e)).sum::<usize>();
    let mut s = format!(
        "legacy import: schema v{}, sha256 {}{}\n",
        r.source_schema,
        &r.sha256[..12.min(r.sha256.len())],
        if r.dry_run {
            ", DRY RUN (nothing written)"
        } else {
            ""
        }
    );
    s.push_str(&format!(
        "orgs created {}, coordinators {}, programmes {} (imported {}, skipped {}), teams {}, jurors {}, criteria {}, scores {}, history {}, ops {}, files {} (copied {}, missing {}), team links {}\n",
        r.orgs_created.len(),
        r.coordinators.len(),
        r.events.len(),
        done.len(),
        skipped,
        sum(|e| e.teams),
        sum(|e| e.jurors),
        sum(|e| e.criteria),
        sum(|e| e.scores),
        sum(|e| e.history),
        sum(|e| e.ops),
        sum(|e| e.files),
        sum(|e| e.files_copied),
        sum(|e| e.files_missing),
        sum(|e| e.team_links),
    ));
    for (i, ev) in r.events.iter().enumerate() {
        s.push_str(&format!(
            "  programme #{} ({}): {}\n",
            i + 1,
            ev.status,
            match &ev.skipped {
                Some(_) => "skipped (already imported)".to_string(),
                None => format!(
                    "teams {}, scores {}, history {}, ranking {}",
                    ev.teams,
                    ev.scores,
                    ev.history,
                    if ev.ranking_equal {
                        "EQUAL"
                    } else {
                        "MISMATCH"
                    }
                ),
            }
        ));
    }
    s.push_str(&format!(
        "warnings {}, {}\n",
        r.warnings.len(),
        if r.committed {
            "committed"
        } else {
            "not committed"
        }
    ));
    s
}

/// Startup import (`LEGACY_IMPORT_PATH`): idempotent through the ledger, logs
/// only counts. Returns a JSON status for `/api/health`.
pub async fn run_at_start(pool: &PgPool, data_dir: &Path) -> Option<serde_json::Value> {
    let path = std::env::var("LEGACY_IMPORT_PATH")
        .ok()
        .filter(|s| !s.trim().is_empty())?;
    let path = PathBuf::from(path.trim());
    if !path.exists() {
        tracing::warn!(
            "LEGACY_IMPORT_PATH {} does not exist, import skipped",
            path.display()
        );
        return Some(serde_json::json!({ "status": "file_missing" }));
    }
    let mut opt = Options {
        data_dir: data_dir.to_path_buf(),
        backup: true,
        uploads: std::env::var("LEGACY_IMPORT_UPLOADS")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from),
        ..Default::default()
    };
    for pair in std::env::var("LEGACY_IMPORT_ORG_MAP")
        .unwrap_or_default()
        .split(',')
    {
        if let Some((a, b)) = pair.split_once('=') {
            opt.org_map
                .insert(a.trim().to_string(), b.trim().to_string());
        }
    }
    match import(pool, &path, &opt).await {
        Ok(rep) => {
            for line in summary_counts(&rep).lines() {
                tracing::info!("{line}");
            }
            let imported = rep.events.iter().filter(|e| e.skipped.is_none()).count();
            let mismatch = rep
                .events
                .iter()
                .filter(|e| e.skipped.is_none() && !e.ranking_equal)
                .count();
            Some(serde_json::json!({
                "status": if mismatch > 0 { "mismatch" } else if imported == 0 { "already_imported" } else { "imported" },
                "programmes": rep.events.len(),
                "imported": imported,
                "ranking_equal": mismatch == 0,
                "files_missing": rep.events.iter().map(|e| e.files_missing).sum::<usize>(),
                "committed": rep.committed,
            }))
        }
        Err(err) => {
            tracing::error!("legacy import failed, nothing written: {err}");
            Some(serde_json::json!({ "status": "failed" }))
        }
    }
}

/// CLI: `munsifim import-legacy <sqlite.db> [--org-map a=b,c=d] [--uploads DIR] [--dry-run] [--no-backup] [--force] [--json FILE]`
pub async fn cli(pool: &PgPool, args: &[String]) -> Res<()> {
    let mut opt = Options {
        data_dir: PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into())),
        backup: true,
        ..Default::default()
    };
    let mut file: Option<PathBuf> = None;
    let mut json_out: Option<PathBuf> = None;
    let mut counts_only = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dry-run" => opt.dry_run = true,
            "--no-backup" => opt.backup = false,
            "--force" => opt.force = true,
            "--counts-only" => counts_only = true,
            "--uploads" => opt.uploads = it.next().map(PathBuf::from),
            "--json" => json_out = it.next().map(PathBuf::from),
            "--org-map" => {
                for pair in it.next().map(|s| s.as_str()).unwrap_or("").split(',') {
                    if let Some((a, b)) = pair.split_once('=') {
                        opt.org_map
                            .insert(a.trim().to_string(), b.trim().to_string());
                    }
                }
            }
            other if !other.starts_with("--") && file.is_none() => {
                file = Some(PathBuf::from(other))
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let file = file.ok_or(
        "usage: munsifim import-legacy <sqlite.db> [--org-map old=new,...] [--uploads DIR] [--dry-run] [--no-backup] [--force] [--counts-only] [--json FILE]",
    )?;
    let rep = import(pool, &file, &opt).await?;
    if counts_only {
        print!("{}", summary_counts(&rep));
    } else {
        print!("{}", summary(&rep));
    }
    if let Some(j) = json_out {
        std::fs::write(&j, serde_json::to_string_pretty(&rep).unwrap_or_default())
            .map_err(e("write json"))?;
    }
    if rep
        .events
        .iter()
        .any(|e| e.skipped.is_none() && !e.ranking_equal)
    {
        return Err("ranking mismatch".into());
    }
    Ok(())
}

/// Rankings of every event in a source file, without importing (for comparisons).
pub fn source_rankings(src: &Path) -> Res<BTreeMap<String, Vec<RankLine>>> {
    let (copy, _, _) = open_copy(src)?;
    let conn = copy.conn.as_ref().ok_or("copy not open")?;
    let mut out = BTreeMap::new();
    for o in orgs(conn).map_err(e("orgs"))? {
        for ev in events(conn, o.id).map_err(e("events"))? {
            let d = load_event(conn, o.id, ev.id).map_err(e("event"))?;
            let r = source_results(
                &d,
                sb(&ev.s, "include_entry", true),
                sf(&ev.s, "entry_max", 50.0),
            );
            out.insert(format!("{}:{}", o.slug, ev.id), rank_lines(&r));
        }
    }
    Ok(out)
}
