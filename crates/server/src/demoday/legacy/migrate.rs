//! Brings a copy of a DemoDayMark SQLite database of any schema version
//! (v0..v16, `PRAGMA user_version`) to v16, step by step, exactly like the
//! Node app's `server/db.ts` migrations (SQL copied verbatim; the JS steps
//! v7, v9 and v10 are ported). Runs only on a temporary copy.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::collections::HashMap;

pub const SCHEMA_VERSION: i64 = 16;

/// `brandName` of shared/brand.ts.
pub fn brand_name(prefix: &str, product: &str) -> String {
    let p = prefix.trim();
    let k = match product {
        "" => "",
        "Hakaton" | "DemoDay" => product,
        _ => "Hakaton",
    };
    if k.is_empty() {
        return if p.is_empty() {
            "Tədbir".into()
        } else {
            p.into()
        };
    }
    if p.is_empty() {
        k.into()
    } else {
        format!("{p} {k}")
    }
}

const V1: &str = r#"
  CREATE TABLE users (
    id            INTEGER PRIMARY KEY,
    role          TEXT NOT NULL CHECK (role IN ('admin','juror')),
    username      TEXT NOT NULL UNIQUE COLLATE NOCASE,
    display_name  TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    active        INTEGER NOT NULL DEFAULT 1,
    created_at    INTEGER NOT NULL
  );
  CREATE TABLE sessions (
    id           TEXT PRIMARY KEY,
    user_id      INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at   INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    user_agent   TEXT,
    ip           TEXT
  );
  CREATE INDEX sessions_user ON sessions(user_id);
  CREATE TABLE event (
    id                INTEGER PRIMARY KEY CHECK (id = 1),
    name              TEXT NOT NULL,
    date              TEXT NOT NULL,
    current_team_id   INTEGER REFERENCES teams(id) ON DELETE SET NULL,
    timer_visible     INTEGER NOT NULL DEFAULT 0,
    timer_running     INTEGER NOT NULL DEFAULT 0,
    timer_offset_sec  REAL NOT NULL DEFAULT 0,
    timer_anchor_at   INTEGER,
    pitch_sec         INTEGER NOT NULL DEFAULT 180,
    qa_sec            INTEGER NOT NULL DEFAULT 120,
    locked            INTEGER NOT NULL DEFAULT 0,
    show_juror_total  INTEGER NOT NULL DEFAULT 0
  );
  CREATE TABLE teams (
    id          INTEGER PRIMARY KEY,
    order_index INTEGER NOT NULL,
    name        TEXT NOT NULL,
    project     TEXT NOT NULL DEFAULT '',
    active      INTEGER NOT NULL DEFAULT 1
  );
  CREATE TABLE criteria (
    id          INTEGER PRIMARY KEY,
    order_index INTEGER NOT NULL,
    key         TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    weight      INTEGER NOT NULL
  );
  CREATE TABLE scores (
    id          INTEGER PRIMARY KEY,
    juror_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    team_id     INTEGER NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    values_json TEXT NOT NULL,
    total       REAL,
    note        TEXT NOT NULL DEFAULT '',
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    UNIQUE (juror_id, team_id)
  );
  CREATE TABLE audit_log (
    id           INTEGER PRIMARY KEY,
    actor_id     INTEGER,
    action       TEXT NOT NULL,
    payload_json TEXT NOT NULL DEFAULT '{}',
    created_at   INTEGER NOT NULL
  );
  CREATE INDEX audit_created ON audit_log(created_at);
"#;

const V2: &str = r#"
  ALTER TABLE event ADD COLUMN reveal_enabled INTEGER NOT NULL DEFAULT 0;
  ALTER TABLE event ADD COLUMN reveal_step INTEGER NOT NULL DEFAULT 0;
  ALTER TABLE event ADD COLUMN reveal_snapshot TEXT;
"#;

const V3: &str = r#"
  ALTER TABLE criteria ADD COLUMN max_score INTEGER NOT NULL DEFAULT 10;
  ALTER TABLE teams ADD COLUMN entry_score REAL;
  ALTER TABLE event ADD COLUMN include_entry INTEGER NOT NULL DEFAULT 1;
  ALTER TABLE event ADD COLUMN entry_max REAL NOT NULL DEFAULT 50;
  UPDATE event SET reveal_enabled = 0, reveal_step = 0, reveal_snapshot = NULL;
"#;

const V4: &str = r#"
  CREATE TABLE juror_invites (
    id          INTEGER PRIMARY KEY,
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash  TEXT NOT NULL UNIQUE,
    created_at  INTEGER NOT NULL,
    expires_at  INTEGER NOT NULL,
    used_at     INTEGER,
    revoked_at  INTEGER
  );
  CREATE INDEX juror_invites_user ON juror_invites(user_id);
  ALTER TABLE scores ADD COLUMN tags_json TEXT NOT NULL DEFAULT '[]';
  ALTER TABLE event ADD COLUMN feedback_tags_json TEXT;
  UPDATE event SET name = trim(substr(name, 1, length(name) - 8)) WHERE lower(name) LIKE '%demo day';
  UPDATE event SET name = trim(substr(name, 1, length(name) - 7)) WHERE lower(name) LIKE '%demoday';
"#;

const V5: &str = "ALTER TABLE event ADD COLUMN reveal_top INTEGER NOT NULL DEFAULT 3;";

const V6: &str = r#"
  ALTER TABLE event ADD COLUMN product TEXT NOT NULL DEFAULT 'Hakaton';
  ALTER TABLE event ADD COLUMN final_order_json TEXT;
  ALTER TABLE event ADD COLUMN reveal_hide_scores INTEGER NOT NULL DEFAULT 0;
  ALTER TABLE event ADD COLUMN reveal_batch INTEGER NOT NULL DEFAULT 1;
"#;

const V7_SQL: &str = r#"
    CREATE TABLE score_history (
      id          INTEGER PRIMARY KEY,
      kind        TEXT NOT NULL CHECK (kind IN ('submit','update','wipe','team.delete','juror.delete')),
      juror_id    INTEGER,
      juror_name  TEXT NOT NULL DEFAULT '',
      team_id     INTEGER,
      team_name   TEXT NOT NULL DEFAULT '',
      values_json TEXT NOT NULL DEFAULT '[]',
      total       REAL,
      note        TEXT NOT NULL DEFAULT '',
      tags_json   TEXT NOT NULL DEFAULT '[]',
      actor_name  TEXT NOT NULL DEFAULT '',
      count       INTEGER,
      created_at  INTEGER NOT NULL
    );
    CREATE INDEX score_history_pair ON score_history(juror_id, team_id, id);
    CREATE INDEX score_history_team ON score_history(team_id, id);
"#;

const V8: &str = r#"
  ALTER TABLE teams ADD COLUMN approval TEXT NOT NULL DEFAULT 'approved';
  ALTER TABLE teams ADD COLUMN members_json TEXT NOT NULL DEFAULT '[]';
  ALTER TABLE teams ADD COLUMN site_url TEXT NOT NULL DEFAULT '';
  ALTER TABLE teams ADD COLUMN video_url TEXT NOT NULL DEFAULT '';
  ALTER TABLE teams ADD COLUMN site_embeddable INTEGER;
  ALTER TABLE teams ADD COLUMN extend_until INTEGER;
  ALTER TABLE teams ADD COLUMN review TEXT NOT NULL DEFAULT 'none';
  ALTER TABLE teams ADD COLUMN review_note TEXT NOT NULL DEFAULT '';
  ALTER TABLE teams ADD COLUMN reviewed_at INTEGER;
  ALTER TABLE teams ADD COLUMN submitted_at INTEGER;
  CREATE TABLE team_links (
    id          INTEGER PRIMARY KEY,
    team_id     INTEGER NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    token_hash  TEXT NOT NULL UNIQUE,
    token_enc   TEXT NOT NULL DEFAULT '',
    created_at  INTEGER NOT NULL,
    revoked_at  INTEGER
  );
  CREATE INDEX team_links_team ON team_links(team_id);
  CREATE TABLE team_sessions (
    id           TEXT PRIMARY KEY,
    team_id      INTEGER NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    created_at   INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    user_agent   TEXT,
    ip           TEXT
  );
  CREATE INDEX team_sessions_team ON team_sessions(team_id);
  CREATE TABLE team_files (
    id          INTEGER PRIMARY KEY,
    team_id     INTEGER NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('presentation','logo')),
    stored      TEXT NOT NULL,
    pdf_stored  TEXT,
    orig_name   TEXT NOT NULL,
    ext         TEXT NOT NULL,
    size        INTEGER NOT NULL,
    pages       INTEGER,
    conv        TEXT,
    active      INTEGER NOT NULL DEFAULT 1,
    uploaded_by TEXT NOT NULL DEFAULT 'team',
    created_at  INTEGER NOT NULL
  );
  CREATE INDEX team_files_team ON team_files(team_id, kind, active);
  CREATE TABLE notifications (
    id          INTEGER PRIMARY KEY,
    target      TEXT NOT NULL CHECK (target IN ('admin','team')),
    team_id     INTEGER REFERENCES teams(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL,
    title       TEXT NOT NULL,
    body        TEXT NOT NULL DEFAULT '',
    read_at     INTEGER,
    created_at  INTEGER NOT NULL
  );
  CREATE INDEX notifications_target ON notifications(target, team_id, id);
  ALTER TABLE event ADD COLUMN team_registration INTEGER NOT NULL DEFAULT 0;
  ALTER TABLE event ADD COLUMN team_can_rename INTEGER NOT NULL DEFAULT 0;
  ALTER TABLE event ADD COLUMN upload_deadline INTEGER;
  ALTER TABLE event ADD COLUMN jurors_see_materials INTEGER NOT NULL DEFAULT 1;
  ALTER TABLE event ADD COLUMN stage_mode TEXT NOT NULL DEFAULT 'auto';
  ALTER TABLE event ADD COLUMN stage_slide INTEGER NOT NULL DEFAULT 1;
  ALTER TABLE event ADD COLUMN stage_intro_at INTEGER;
"#;

const V11: &str = r#"
  CREATE TABLE score_ops (
    id           INTEGER PRIMARY KEY,
    op_id        TEXT NOT NULL,
    org_id       INTEGER NOT NULL,
    event_id     INTEGER NOT NULL,
    juror_id     INTEGER NOT NULL,
    team_id      INTEGER,
    status       TEXT NOT NULL CHECK (status IN ('applied','rejected')),
    http_status  INTEGER NOT NULL DEFAULT 200,
    error        TEXT NOT NULL DEFAULT '',
    values_json  TEXT NOT NULL DEFAULT '{}',
    note         TEXT NOT NULL DEFAULT '',
    tags_json    TEXT NOT NULL DEFAULT '[]',
    result_json  TEXT,
    tries        INTEGER NOT NULL DEFAULT 1,
    client_at    INTEGER,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    UNIQUE (juror_id, op_id)
  );
  CREATE INDEX score_ops_event ON score_ops(org_id, event_id, status, id);
"#;

const V12: &str = r#"
  CREATE TABLE archive_imports (
    id              INTEGER PRIMARY KEY,
    org_id          INTEGER NOT NULL,
    event_id        INTEGER NOT NULL,
    source_file     TEXT NOT NULL,
    source_sha256   TEXT NOT NULL,
    source_schema   INTEGER NOT NULL,
    source_org_id   INTEGER NOT NULL,
    source_event_id INTEGER NOT NULL,
    source_name     TEXT NOT NULL DEFAULT '',
    content_key     TEXT NOT NULL,
    auto_match      TEXT,
    stats_json      TEXT NOT NULL DEFAULT '{}',
    actor_id        INTEGER,
    created_at      INTEGER NOT NULL,
    UNIQUE (org_id, source_sha256, source_org_id, source_event_id)
  );
  CREATE INDEX archive_imports_key ON archive_imports(org_id, content_key);
"#;

const V13: &str = r#"
  UPDATE event SET
    name = CASE WHEN trim(name) = '' THEN (CASE WHEN product = 'DemoDay' THEN 'DemoDay' ELSE 'Hakaton' END)
                ELSE trim(name) || ' ' || (CASE WHEN product = 'DemoDay' THEN 'DemoDay' ELSE 'Hakaton' END) END,
    product = ''
  WHERE product <> '';
"#;

const V14: &str = r#"
  ALTER TABLE event ADD COLUMN team_pick_hash TEXT;
  ALTER TABLE event ADD COLUMN team_pick_enc TEXT;
  CREATE UNIQUE INDEX event_team_pick ON event(team_pick_hash) WHERE team_pick_hash IS NOT NULL;
  ALTER TABLE teams ADD COLUMN claimed_at INTEGER;
  UPDATE teams SET claimed_at = (SELECT MIN(s.created_at) FROM team_sessions s WHERE s.team_id = teams.id);
"#;

const V15: &str = r#"
  ALTER TABLE event ADD COLUMN team_rename_limit INTEGER;
  ALTER TABLE teams ADD COLUMN renames INTEGER NOT NULL DEFAULT 0;
"#;

const V16: &str = r#"
  ALTER TABLE event ADD COLUMN juror_pick_hash TEXT;
  ALTER TABLE event ADD COLUMN juror_pick_enc TEXT;
  CREATE UNIQUE INDEX event_juror_pick ON event(juror_pick_hash) WHERE juror_pick_hash IS NOT NULL;
"#;

const EVENT_TABLES: [&str; 10] = [
    "users",
    "teams",
    "criteria",
    "scores",
    "score_history",
    "juror_invites",
    "team_links",
    "team_sessions",
    "team_files",
    "notifications",
];

/// v7: permanent scoring history, backfilled from the audit log.
fn v7(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(V7_SQL)?;
    let crit: HashMap<String, (String, i64)> = db
        .prepare("SELECT key, name, max_score FROM criteria")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (r.get::<_, String>(1)?, r.get::<_, i64>(2)?),
            ))
        })?
        .collect::<Result<_, _>>()?;
    let users: HashMap<i64, String> = db
        .prepare("SELECT id, display_name FROM users")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let teams: HashMap<i64, String> = db
        .prepare("SELECT id, name FROM teams")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let rows: Vec<(Option<i64>, String, String, i64)> = db
        .prepare(
            "SELECT actor_id, action, payload_json, created_at FROM audit_log
              WHERE action IN ('score.submit','score.update','scores.wipe','team.delete','juror.delete') ORDER BY id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let mut ins = db.prepare(
        "INSERT INTO score_history (kind, juror_id, juror_name, team_id, team_name, values_json, total, note, tags_json, actor_name, count, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )?;
    for (actor_id, action, payload, at) in rows {
        let Ok(p) = serde_json::from_str::<Value>(&payload) else {
            continue;
        };
        let actor = actor_id
            .and_then(|a| users.get(&a).cloned())
            .unwrap_or_default();
        if action == "scores.wipe" {
            ins.execute(params![
                "wipe",
                None::<i64>,
                "",
                None::<i64>,
                "",
                "[]",
                None::<f64>,
                "",
                "[]",
                actor,
                p.get("deleted").and_then(|v| v.as_i64()),
                at
            ])?;
            continue;
        }
        if action == "team.delete" || action == "juror.delete" {
            let deleted = p.get("scoresDeleted").and_then(|v| v.as_i64()).unwrap_or(0);
            if deleted == 0 {
                continue;
            }
            let id = p.get("id").and_then(|v| v.as_i64());
            let is_team = action == "team.delete";
            let jname = if is_team {
                String::new()
            } else {
                id.and_then(|i| users.get(&i).cloned())
                    .unwrap_or_else(|| format!("Münsif #{}", id.unwrap_or(0)))
            };
            let tname = if is_team {
                id.and_then(|i| teams.get(&i).cloned())
                    .unwrap_or_else(|| format!("Komanda #{}", id.unwrap_or(0)))
            } else {
                String::new()
            };
            ins.execute(params![
                action,
                if is_team { None } else { id },
                jname,
                if is_team { id } else { None },
                tname,
                "[]",
                None::<f64>,
                "",
                "[]",
                actor,
                deleted,
                at
            ])?;
            continue;
        }
        let values: Vec<Value> = p
            .get("values")
            .and_then(|v| v.as_object())
            .map(|o| {
                o.iter()
                    .map(|(k, v)| {
                        let c = crit.get(k);
                        serde_json::json!({"key": k, "name": c.map(|c| c.0.clone()).unwrap_or_else(|| k.clone()),
                            "max": c.map(|c| Value::from(c.1)).unwrap_or(Value::Null), "v": v})
                    })
                    .collect()
            })
            .unwrap_or_default();
        let team_id = p.get("teamId").and_then(|v| v.as_i64());
        let tname = team_id
            .and_then(|t| teams.get(&t).cloned())
            .unwrap_or_else(|| {
                format!(
                    "Komanda #{}",
                    team_id
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| "undefined".into())
                )
            });
        let jname = if actor.is_empty() {
            format!("Münsif #{}", actor_id.unwrap_or(0))
        } else {
            actor.clone()
        };
        ins.execute(params![
            if action == "score.submit" {
                "submit"
            } else {
                "update"
            },
            actor_id,
            jname,
            team_id,
            tname,
            serde_json::to_string(&values).unwrap_or_else(|_| "[]".into()),
            p.get("total").and_then(|v| v.as_f64()),
            p.get("note").and_then(|v| v.as_str()).unwrap_or(""),
            serde_json::to_string(p.get("tags").unwrap_or(&Value::Array(vec![])))
                .unwrap_or_else(|_| "[]".into()),
            actor,
            None::<i64>,
            at
        ])?;
    }
    Ok(())
}

/// v9: organisations. Every row belongs to org 1 ("root"). The Node app rebuilds
/// `event` and `criteria` to change their constraints; for reading, adding the
/// column is equivalent (no row is copied or changed).
fn v9(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE orgs (
            id         INTEGER PRIMARY KEY,
            slug       TEXT NOT NULL UNIQUE COLLATE NOCASE,
            name       TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            active     INTEGER NOT NULL DEFAULT 1
          );",
    )?;
    let ev: Option<(String, String)> = db
        .query_row("SELECT name, product FROM event WHERE id = 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let name = ev
        .map(|(n, p)| brand_name(&n, &p))
        .unwrap_or_else(|| "munsif.im".into());
    db.execute(
        "INSERT INTO orgs (id, slug, name, created_at, active) VALUES (1, 'root', ?, ?, 1)",
        params![name, now_ms()],
    )?;
    db.execute_batch(
        "ALTER TABLE event ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE criteria ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE users ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE users ADD COLUMN is_root INTEGER NOT NULL DEFAULT 0;
         UPDATE users SET is_root = 1 WHERE role = 'admin';
         ALTER TABLE teams ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE scores ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE score_history ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE audit_log ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE juror_invites ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE team_links ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE team_sessions ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE team_files ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;
         ALTER TABLE notifications ADD COLUMN org_id INTEGER NOT NULL DEFAULT 1;",
    )
}

/// v10: events (one active per org); every per-event row gets its org's active event.
fn v10(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE events (
            id            INTEGER PRIMARY KEY,
            org_id        INTEGER NOT NULL,
            name          TEXT NOT NULL,
            status        TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','archived')),
            created_at    INTEGER NOT NULL,
            archived_at   INTEGER,
            settings_json TEXT,
            stats_json    TEXT
          );
          CREATE TABLE event_files (
            id          INTEGER PRIMARY KEY,
            org_id      INTEGER NOT NULL,
            event_id    INTEGER NOT NULL,
            title       TEXT NOT NULL DEFAULT '',
            stored      TEXT NOT NULL,
            pdf_stored  TEXT,
            orig_name   TEXT NOT NULL,
            ext         TEXT NOT NULL,
            size        INTEGER NOT NULL,
            pages       INTEGER,
            conv        TEXT,
            order_index INTEGER NOT NULL DEFAULT 0,
            deleted_at  INTEGER,
            created_at  INTEGER NOT NULL
          );
          ALTER TABLE event ADD COLUMN stage_scene TEXT NOT NULL DEFAULT 'team';
          ALTER TABLE event ADD COLUMN stage_event_file INTEGER;
          ALTER TABLE event ADD COLUMN event_slide INTEGER NOT NULL DEFAULT 1;
          ALTER TABLE event ADD COLUMN event_bubble INTEGER NOT NULL DEFAULT 0;
          ALTER TABLE event ADD COLUMN team_slide_control INTEGER NOT NULL DEFAULT 1;
          ALTER TABLE event ADD COLUMN last5_fx INTEGER NOT NULL DEFAULT 1;
          ALTER TABLE event ADD COLUMN stage_sound INTEGER NOT NULL DEFAULT 1;",
    )?;
    let rows: Vec<(i64, i64, String, String, i64)> = db
        .prepare(
            "SELECT e.id, e.org_id, e.name, e.product, o.created_at FROM event e JOIN orgs o ON o.id = e.org_id ORDER BY e.id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    for (id, org, name, product, created) in rows {
        db.execute(
            "INSERT INTO events (id, org_id, name, status, created_at) VALUES (?, ?, ?, 'active', ?)",
            params![id, org, brand_name(&name, &product), if created != 0 { created } else { now_ms() }],
        )?;
    }
    db.execute(
        "INSERT INTO events (org_id, name, status, created_at) SELECT o.id, o.name, 'active', o.created_at FROM orgs o
          WHERE NOT EXISTS (SELECT 1 FROM events e WHERE e.org_id = o.id)",
        [],
    )?;
    for t in EVENT_TABLES {
        db.execute_batch(&format!(
            "ALTER TABLE {t} ADD COLUMN event_id INTEGER NOT NULL DEFAULT 0;
             UPDATE {t} SET event_id = COALESCE((SELECT ev.id FROM events ev WHERE ev.org_id = {t}.org_id AND ev.status = 'active'), 0);"
        ))?;
    }
    Ok(())
}

fn now_ms() -> i64 {
    super::super::repo::now_ms()
}

/// Upgrades the (temporary copy of the) database to v16; returns its original version.
pub fn upgrade(db: &Connection) -> rusqlite::Result<i64> {
    let from: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for v in from..SCHEMA_VERSION {
        db.execute_batch("BEGIN")?;
        let r = match v {
            0 => db.execute_batch(V1),
            1 => db.execute_batch(V2),
            2 => db.execute_batch(V3),
            3 => db.execute_batch(V4),
            4 => db.execute_batch(V5),
            5 => db.execute_batch(V6),
            6 => v7(db),
            7 => db.execute_batch(V8),
            8 => v9(db),
            9 => v10(db),
            10 => db.execute_batch(V11),
            11 => db.execute_batch(V12),
            12 => db.execute_batch(V13),
            13 => db.execute_batch(V14),
            14 => db.execute_batch(V15),
            _ => db.execute_batch(V16),
        }
        .and_then(|_| db.execute_batch(&format!("PRAGMA user_version = {}", v + 1)));
        match r {
            Ok(()) => db.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = db.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    }
    Ok(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_names() {
        assert_eq!(brand_name("Ignite", "DemoDay"), "Ignite DemoDay");
        assert_eq!(brand_name("", "Hakaton"), "Hakaton");
        assert_eq!(brand_name("IDDA Hakaton 2026", ""), "IDDA Hakaton 2026");
        assert_eq!(brand_name("", ""), "Tədbir");
        assert_eq!(brand_name("X", "weird"), "X Hakaton");
    }

    #[test]
    fn empty_database_reaches_v16() {
        let db = Connection::open_in_memory().unwrap();
        assert_eq!(upgrade(&db).unwrap(), 0);
        let v: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 16);
        // an org without an event row still gets its event
        let n: i64 = db
            .query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn v6_database_with_audit_backfills_history() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA user_version = 0").unwrap();
        db.execute_batch(V1).unwrap();
        db.execute_batch(V2).unwrap();
        db.execute_batch(V3).unwrap();
        db.execute_batch(V4).unwrap();
        db.execute_batch(V5).unwrap();
        db.execute_batch(V6).unwrap();
        db.execute_batch(
            "PRAGMA user_version = 6;
             INSERT INTO event (id, name, date, product) VALUES (1, 'Ignite', '2026-05-01', 'DemoDay');
             INSERT INTO users VALUES (2, 'juror', 'j1', 'Əli', 'x', 1, 1);
             INSERT INTO teams (id, order_index, name) VALUES (5, 0, 'Pycore');
             INSERT INTO criteria (id, order_index, key, name, weight, max_score) VALUES (1, 0, 'k', 'Komanda', 10, 10);
             INSERT INTO audit_log (actor_id, action, payload_json, created_at) VALUES (2, 'score.submit', '{\"teamId\":5,\"values\":{\"k\":7},\"total\":7}', 100);",
        )
        .unwrap();
        assert_eq!(upgrade(&db).unwrap(), 6);
        let (kind, jn, tn, vals, ev, org): (String, String, String, String, i64, String) = db
            .query_row(
                "SELECT h.kind, h.juror_name, h.team_name, h.values_json, h.event_id, o.name FROM score_history h, orgs o",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .unwrap();
        assert_eq!(
            (kind.as_str(), jn.as_str(), tn.as_str(), ev),
            ("submit", "Əli", "Pycore", 1)
        );
        assert!(vals.contains("\"Komanda\""));
        assert_eq!(org, "Ignite DemoDay");
        let name: String = db
            .query_row("SELECT name FROM event", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Ignite DemoDay");
    }
}
