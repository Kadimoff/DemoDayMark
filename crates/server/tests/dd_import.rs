//! Legacy import (`munsifim import-legacy`): every fixture file written by the
//! Node app's own releases (schema v3, v6 by SQL; v7..v11 with the frozen
//! writers; v16 with the current code, see tools/legacy/make-fixtures.mts)
//! imports with the same final ranking the Node app computes (expected.json),
//! keeps counts, is idempotent, keeps argon2 coordinator passwords and team links.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{json, Value};
use server::demoday::legacy::{self, Options, RankLine};
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legacy")
}

fn expected() -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir().join("expected.json")).unwrap()).unwrap()
}

fn lines(v: &Value) -> Vec<RankLine> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| RankLine {
            name: x["name"].as_str().unwrap().to_string(),
            rank: x["rank"].as_u64().map(|r| r as u32),
            score: x["score"].as_f64(),
            demo: x["demo"].as_f64(),
            entry: x["entry"].as_f64(),
            n: x["n"].as_u64().unwrap() as u32,
        })
        .collect()
}

fn opts(data: &std::path::Path) -> Options {
    Options {
        data_dir: data.to_path_buf(),
        uploads: Some(dir().join("uploads")),
        backup: false,
        ..Default::default()
    }
}

const FILES: [&str; 8] = [
    "v3.db", "v6.db", "v7.db", "v8.db", "v9.db", "v10.db", "v11.db", "v16.db",
];

/// The Rust port of the old migrations + scoring gives the Node app's rankings for every file.
#[test]
fn source_rankings_equal_node() {
    let exp = expected();
    let mut programs = 0;
    for f in FILES {
        let got = legacy::source_rankings(&dir().join(f)).unwrap();
        let want = exp[f]["programs"].as_object().unwrap();
        assert_eq!(got.len(), want.len(), "{f}: programs");
        for (k, v) in want {
            assert_eq!(got[k], lines(v), "{f} {k}");
            programs += 1;
        }
    }
    assert_eq!(programs, 12);
}

#[tokio::test]
async fn import_every_schema_version() {
    let db = TestDb::new().await;
    let exp = expected();
    let data = std::env::temp_dir().join(format!("dd-import-{}", uuid::Uuid::new_v4().simple()));
    let mut total = (0usize, 0usize, 0usize, 0usize);
    for f in FILES {
        let path = dir().join(f);
        // dry run first: nothing is written
        let (before,): (i64,) = sqlx::query_as("select count(*) from programs")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        let dry = legacy::import(
            &db.pool,
            &path,
            &Options {
                dry_run: true,
                ..opts(&data)
            },
        )
        .await
        .unwrap();
        assert!(!dry.committed);
        let (after,): (i64,) = sqlx::query_as("select count(*) from programs")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(before, after, "{f}: dry run wrote");

        let rep = legacy::import(&db.pool, &path, &opts(&data))
            .await
            .unwrap_or_else(|e| panic!("{f}: {e}"));
        println!("{}", legacy::summary(&rep));
        assert!(rep.committed);
        assert_eq!(rep.source_schema, exp[f]["schema"].as_i64().unwrap());
        let want = exp[f]["programs"].as_object().unwrap();
        let mut teams = 0;
        let mut scores = 0;
        let mut hist = 0;
        for ev in &rep.events {
            let key = format!("{}:{}", ev.source_org, ev.source_event_id);
            if ev.skipped.is_some() {
                assert!(
                    lines(&want[&key]).iter().all(|l| l.rank.is_none()),
                    "{f} {key} skipped with scores"
                );
                continue;
            }
            assert!(ev.ranking_equal, "{f} {key}");
            assert_eq!(
                ev.ranking,
                lines(&want[&key]),
                "{f} {key}: ranking differs from the Node app"
            );
            teams += ev.teams;
            scores += ev.scores;
            hist += ev.history;
            total.0 += 1;
        }
        let c = &exp[f]["counts"];
        assert_eq!(scores as i64, c["scores"].as_i64().unwrap(), "{f}: scores");
        assert_eq!(
            hist as i64,
            c["score_history"].as_i64().unwrap(),
            "{f}: history"
        );
        assert!(teams as i64 <= c["teams"].as_i64().unwrap());
        total.1 += teams;
        total.2 += scores;
        total.3 += hist;

        // idempotent: the same file again changes nothing
        let again = legacy::import(&db.pool, &path, &opts(&data)).await.unwrap();
        assert!(
            again.events.iter().all(|e| e.skipped.is_some()),
            "{f}: second import"
        );
        let (n,): (i64,) = sqlx::query_as("select count(*) from programs")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            n,
            after + rep.events.iter().filter(|e| e.skipped.is_none()).count() as i64
        );
    }
    println!(
        "imported {} programmes, {} teams, {} scores, {} history rows",
        total.0, total.1, total.2, total.3
    );
    // files: present ones copied into DATA_DIR, missing ones flagged
    let (copied, missing): (i64, i64) = sqlx::query_as(
        "select count(*) filter (where not missing), count(*) filter (where missing) from dd_team_files",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!((copied, missing), (5, 5));
    let (p,): (String,) =
        sqlx::query_as("select path from dd_team_files where not missing limit 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert!(data.join(&p).is_file());
    // the same content in another file (bytes differ) is recognised and skipped
    let copy = data.join("v3-copy.db");
    std::fs::copy(dir().join("v3.db"), &copy).unwrap();
    {
        let c = rusqlite::Connection::open(&copy).unwrap();
        c.execute("insert into audit_log (actor_id, action, payload_json, created_at) values (null, 'x', '{}', 1)", [])
            .unwrap();
    }
    let dup = legacy::import(&db.pool, &copy, &opts(&data)).await.unwrap();
    assert!(
        dup.events
            .iter()
            .all(|e| e.skipped.as_deref().unwrap_or("").contains("another file")),
        "{dup:?}"
    );
    let _ = std::fs::remove_dir_all(&data);
    db.drop().await;
}

#[tokio::test]
async fn imported_data_works_in_the_app() {
    let db = TestDb::new().await;
    let exp = expected();
    let data = std::env::temp_dir().join(format!("dd-import-{}", uuid::Uuid::new_v4().simple()));
    let mut o = opts(&data);
    o.org_map.insert("root".into(), "munsif".into());
    let rep = legacy::import(&db.pool, &dir().join("v16.db"), &o)
        .await
        .unwrap();
    assert!(
        rep.orgs_created.contains(&"munsif".to_string())
            && rep.orgs_created.contains(&"idda".to_string())
    );
    let app = server::build_app(state(&db.pool));

    // the coordinator signs in with the old password (argon2id hash kept)
    let (tok, _) = app::ssr::svc::account::login(&db.pool, "idda-coord", "legacy-pass-123")
        .await
        .expect("legacy password");
    let coord = format!("msid={tok}");
    let st = get(&app, "/dd/api/admin/state", &coord).await;
    assert_eq!(st.status, StatusCode::OK, "{}", st.body);
    let st = st.json();
    assert_eq!(st["archived"], false);
    let ranking: Vec<RankLine> = st["results"]["ranking"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| RankLine {
            name: x["name"].as_str().unwrap().into(),
            rank: x["rank"].as_u64().map(|r| r as u32),
            score: x["score"].as_f64(),
            demo: x["demo"].as_f64(),
            entry: x["entry"].as_f64(),
            n: x["n"].as_u64().unwrap() as u32,
        })
        .collect();
    assert_eq!(ranking, lines(&exp["v16.db"]["programs"]["idda:3"]));
    // the old team link still signs the team in
    let code = exp["v16.db"]["teamCode"].as_str().unwrap();
    let t = post(&app, "/dd/api/t/login", "", json!({"code": code})).await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.body);
    let ts = get(&app, "/dd/api/team/state", &t.cookie("mjt").unwrap())
        .await
        .json();
    assert_eq!(ts["name"], "Pycore idda");
    // the old org-1 programmes are archived/active as they were, and the root org's old root became its coordinator
    let progs: Vec<(String, String)> = sqlx::query_as(
        "select p.name, p.status from programs p join orgs o on o.id = p.org_id where o.slug = 'munsif' order by p.id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        progs,
        vec![
            ("Ignite DemoDay".to_string(), "archived".to_string()),
            ("TechConnect Hakaton".to_string(), "active".to_string())
        ]
    );
    assert!(rep
        .coordinators
        .iter()
        .any(|c| c.starts_with("admin") && c.contains("old root")));
    // history keeps old -> new of the update in the old app
    let (tok2, _) = app::ssr::svc::account::login(&db.pool, "admin", "admin-pass-123")
        .await
        .expect("old root password");
    let h = get(&app, "/dd/api/admin/history", &format!("msid={tok2}"))
        .await
        .json();
    let upd = h
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "update")
        .expect("update row");
    assert!(upd["values"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["prev"].is_number()));
    // the archived Ignite programme still has its frozen reveal
    let (snap,): (Option<Value>,) = sqlx::query_as(
        "select e.reveal_snapshot from dd_events e join programs p on p.id = e.program_id where p.name = 'Ignite DemoDay'",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    let snap = snap.expect("snapshot");
    assert!(snap["entries"].as_array().unwrap().len() >= 3);
    assert!(snap["entries"][0]["team_id"].as_i64().unwrap() > 0);
    let _ = std::fs::remove_dir_all(&data);
    db.drop().await;
}
