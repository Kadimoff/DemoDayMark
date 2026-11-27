//! DemoDay integration tests: setup, juror QR sign-in, idempotent score ops,
//! privacy, results and exports, reveal, org isolation (404), archived
//! programmes (read-only), WebSocket audiences.
//!
//! Run: TEST_DATABASE_URL=postgres://munsifim@127.0.0.1:5460/munsifim_test cargo test --release -p server --test demoday

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

#[tokio::test]
async fn setup_scoring_results_reveal() {
    let db = TestDb::new().await;
    let app = server::build_app(state(&db.pool));
    let o = org(&db.pool, "acme").await;

    // not enabled yet
    let r = get(&app, "/dd/api/admin/state", &o.coord).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"], "dd.err.not_enabled");

    let (teams, jurors) = demoday(&app, &o, 3, 3).await;
    let st = get(&app, "/dd/api/admin/state", &o.coord).await.json();
    let crit = st["criteria"].as_array().unwrap();
    assert_eq!(crit.len(), 6);
    assert_eq!(
        crit.iter()
            .map(|c| c["max_score"].as_i64().unwrap())
            .sum::<i64>(),
        50
    );
    assert_eq!(crit[2]["name"], "Biznes Model");
    assert_eq!(st["jurors"].as_array().unwrap().len(), 3);
    assert!(st["jurors"]
        .as_array()
        .unwrap()
        .iter()
        .all(|j| j["claimed"] == true));

    // a juror invite works once
    let r = post(
        &app,
        "/dd/api/admin/jurors/add",
        &o.coord,
        json!({"ttl_h": 72}),
    )
    .await;
    let code = r.json()["link"]
        .as_str()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .to_string();
    assert!(r.json()["qr_svg"].as_str().unwrap().starts_with("<svg"));
    let info = get(&app, &format!("/dd/api/j/{code}"), "").await.json();
    assert_eq!(info["valid"], true);
    let ok = post(
        &app,
        "/dd/api/j/redeem",
        "",
        json!({"code": code, "name": "Əli Həsənov"}),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);
    let again = post(
        &app,
        "/dd/api/j/redeem",
        "",
        json!({"code": code, "name": "Başqası"}),
    )
    .await;
    assert_eq!(again.status, StatusCode::GONE);
    assert_eq!(
        get(&app, &format!("/dd/api/j/{code}"), "").await.json()["reason"],
        "dd.join.used"
    );

    // juror state: own data only, entry scores visible, no results
    let js = get(&app, "/dd/api/juror/state", &jurors[0]).await;
    assert_eq!(js.status, StatusCode::OK, "{}", js.body);
    let js = js.json();
    assert_eq!(js["teams"].as_array().unwrap().len(), 3);
    assert_eq!(js["teams"][0]["entry_score"], 40.0);
    assert!(js.get("results").is_none() && !js.to_string().contains("matrix"));
    assert!(get(&app, "/dd/api/admin/state", &jurors[0]).await.status == StatusCode::UNAUTHORIZED);

    // scores: team 1 gets 50 and 40, team 2 gets 30, team 3 nothing
    let full = values(&js, 10);
    let s1 = post(
        &app,
        "/dd/api/juror/score",
        &jurors[0],
        json!({"team_id": teams[0], "values": full, "op_id": "op-aaaaaaaa1"}),
    )
    .await;
    assert_eq!(s1.status, StatusCode::OK, "{}", s1.body);
    assert_eq!(s1.json()["duplicate"], false);
    // retry of the same op: stored result, nothing changes
    let dup = post(
        &app,
        "/dd/api/juror/score",
        &jurors[0],
        json!({"team_id": teams[0], "values": values(&js, 2), "op_id": "op-aaaaaaaa1"}),
    )
    .await;
    assert_eq!(dup.status, StatusCode::OK);
    assert_eq!(dup.json()["duplicate"], true);
    assert_eq!(dup.json()["values"], s1.json()["values"]);
    let mut eight = values(&js, 8);
    eight["teqdimat"] = json!(4);
    eight["tesir"] = json!(4);
    let r = post(
        &app,
        "/dd/api/juror/score",
        &jurors[1],
        json!({"team_id": teams[0], "values": eight, "op_id": "op-bbbbbbbb1"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = post(
        &app,
        "/dd/api/juror/score",
        &jurors[2],
        json!({"team_id": teams[1], "values": values(&js, 6), "op_id": "op-cccccccc1"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    // invalid: missing criterion and out of range are refused and kept
    let mut bad = values(&js, 5);
    bad.as_object_mut().unwrap().remove("bazar");
    let r = post(
        &app,
        "/dd/api/juror/score",
        &jurors[2],
        json!({"team_id": teams[2], "values": bad, "op_id": "op-dddddddd1"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"], "dd.err.missing");
    let mut big = values(&js, 5);
    big["teqdimat"] = json!(6);
    let r = post(
        &app,
        "/dd/api/juror/score",
        &jurors[2],
        json!({"team_id": teams[2], "values": big, "op_id": "op-eeeeeeee1"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let (rej,): (i64,) =
        sqlx::query_as("select count(*) from dd_score_ops where status = 'rejected'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(rej, 2);
    // update -> history keeps old -> new
    let r = post(&app, "/dd/api/juror/score", &jurors[2], json!({"team_id": teams[1], "values": values(&js, 7), "op_id": "op-cccccccc2", "note": "yaxşı"})).await;
    assert_eq!(r.status, StatusCode::OK);
    let h = get(&app, "/dd/api/admin/history", &o.coord).await.json();
    let h = h.as_array().unwrap();
    assert_eq!(h.len(), 4);
    assert_eq!(h[0]["kind"], "update");
    assert_eq!(h[0]["values"][1]["prev"], 6.0);
    assert_eq!(h[0]["values"][1]["v"], 7.0);
    assert_eq!(h[0]["prev_total"], 34.0);

    // results: team1 = 40 + (50+40)/2 = 85, team2 = 41 + 38 = 79, team3 unscored
    let st = get(&app, "/dd/api/admin/state", &o.coord).await.json();
    let rk = st["results"]["ranking"].as_array().unwrap();
    assert_eq!(rk[0]["team_id"], teams[0]);
    assert_eq!(rk[0]["score"], 85.0);
    assert_eq!(rk[0]["demo"], 45.0);
    assert_eq!(rk[1]["score"], 79.0);
    assert_eq!(rk[2]["rank"], serde_json::Value::Null);
    assert_eq!(st["results"]["done"], 3);
    assert_eq!(st["results"]["need"], 12);

    // exports
    let x = get(&app, "/dd/api/admin/results.xlsx", &o.coord).await;
    assert_eq!(x.status, StatusCode::OK);
    assert!(x.body.as_bytes().starts_with(b"PK"));
    let x = get(&app, "/dd/api/admin/history.xlsx", &o.coord).await;
    assert_eq!(x.status, StatusCode::OK);
    let p = get(&app, "/dd/admin/results.html", &o.coord).await;
    assert!(p.body.contains("85.00") && p.body.contains("@page"));
    assert_eq!(
        get(&app, "/dd/api/admin/results.xlsx", &jurors[0])
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // lock: scores refused with 423 (op kept)
    assert_eq!(
        post(
            &app,
            "/dd/api/admin/lock",
            &o.coord,
            json!({"locked": true})
        )
        .await
        .status,
        StatusCode::OK
    );
    let r = post(
        &app,
        "/dd/api/juror/score",
        &jurors[2],
        json!({"team_id": teams[2], "values": values(&js, 5), "op_id": "op-ffffffff1"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::LOCKED);
    post(
        &app,
        "/dd/api/admin/lock",
        &o.coord,
        json!({"locked": false}),
    )
    .await;

    // stage + timer, public state never carries scores
    assert_eq!(
        post(
            &app,
            "/dd/api/admin/stage/team",
            &o.coord,
            json!({"team_id": teams[1]})
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        post(
            &app,
            "/dd/api/admin/timer",
            &o.coord,
            json!({"action": "pitch"})
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        post(
            &app,
            "/dd/api/admin/timer/adjust",
            &o.coord,
            json!({"add_sec": 30})
        )
        .await
        .status,
        StatusCode::OK
    );
    let pubs = get(&app, "/dd/api/o/acme/state", "").await;
    assert_eq!(pubs.status, StatusCode::OK);
    let pj = pubs.json();
    assert_eq!(pj["stage"]["team"]["id"], teams[1]);
    assert_eq!(pj["stage"]["team"]["index"], 2);
    assert_eq!(pj["stage"]["timer"]["running"], true);
    assert_eq!(pj["can_control"], false);
    assert!(!pubs.body.contains("\"score\"") && !pubs.body.contains("entry_score"));
    assert_eq!(
        get(&app, "/dd/api/o/acme/state", &o.coord).await.json()["can_control"],
        true
    );
    assert_eq!(
        post(&app, "/dd/api/o/acme/slide", "", json!({"delta": 1}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // reveal: nothing public until allowed; then place by place from the bottom
    let r0 = get(&app, "/dd/api/o/acme/state", "").await.json();
    assert_eq!(r0["reveal"]["enabled"], false);
    assert!(r0["reveal"]["revealed"].as_array().unwrap().is_empty());
    post(
        &app,
        "/dd/api/admin/reveal",
        &o.coord,
        json!({"op": "enable"}),
    )
    .await;
    let st = get(&app, "/dd/api/admin/state", &o.coord).await.json();
    assert_eq!(st["locked"], true);
    assert_eq!(st["reveal"]["steps_total"], 4);
    post(
        &app,
        "/dd/api/admin/reveal",
        &o.coord,
        json!({"op": "next"}),
    )
    .await;
    let p = get(&app, "/dd/api/o/acme/state", "").await.json();
    assert_eq!(p["reveal"]["suspense"]["rank"], 2);
    assert!(p["reveal"]["revealed"].as_array().unwrap().is_empty());
    assert!(!p
        .to_string()
        .contains("acme Komanda 2\",\"project\":\"Layihə 2\",\"rank"));
    post(
        &app,
        "/dd/api/admin/reveal",
        &o.coord,
        json!({"op": "next"}),
    )
    .await;
    let p = get(&app, "/dd/api/o/acme/state", "").await.json();
    assert_eq!(p["reveal"]["revealed"][0]["name"], "acme Komanda 2");
    assert!(!p.to_string().contains("acme Komanda 1"));

    // QR sheet: every active team has a code; a team signs in with it
    let q = get(&app, "/dd/api/admin/qr", &o.coord).await.json();
    assert_eq!(q["teams"].as_array().unwrap().len(), 3);
    let code = q["teams"][0]["code"].as_str().unwrap().to_string();
    assert_eq!(
        post(
            &app,
            "/dd/api/t/login",
            "",
            json!({"code": "AAAA-BBBB-CCCC"})
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    let tl = post(
        &app,
        "/dd/api/t/login",
        "",
        json!({"code": code.to_lowercase()}),
    )
    .await;
    assert_eq!(tl.status, StatusCode::OK);
    let tc = tl.cookie("mjt").unwrap();
    let ts = get(&app, "/dd/api/team/state", &tc).await.json();
    assert_eq!(ts["id"], teams[0]);
    assert_eq!(ts["queue"]["position"], 1);
    assert_eq!(ts["queue"]["current"], 2);
    assert!(!ts.to_string().contains("\"score\""));
    // a team cannot turn slides while another team is on stage
    assert_eq!(
        post(&app, "/dd/api/team/slide", &tc, json!({"delta": 1}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    db.drop().await;
}

#[tokio::test]
async fn org_isolation_and_archived_programmes() {
    let db = TestDb::new().await;
    let app = server::build_app(state(&db.pool));
    let a = org(&db.pool, "orga").await;
    let b = org(&db.pool, "orgb").await;
    let (ta, ja) = demoday(&app, &a, 2, 1).await;
    let (tb, jb) = demoday(&app, &b, 2, 1).await;

    // B's coordinator cannot touch A's rows: 404
    for (path, body) in [
        (
            "/dd/api/admin/teams/save",
            json!({"id": ta[0], "name": "x"}),
        ),
        ("/dd/api/admin/teams/delete", json!({"id": ta[0]})),
        ("/dd/api/admin/stage/team", json!({"team_id": ta[0]})),
        ("/dd/api/admin/teams/code", json!({"id": ta[0]})),
        ("/dd/api/admin/jurors/invite", json!({"id": 1})),
    ] {
        let r = post(&app, path, &b.coord, body).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{path}: {}", r.body);
    }
    let sb = get(&app, "/dd/api/admin/state", &b.coord).await.json();
    assert!(!sb.to_string().contains("orga Komanda"));
    // a juror of A cannot score B's team, and sees only A
    let js = get(&app, "/dd/api/juror/state", &ja[0]).await.json();
    assert!(!js.to_string().contains("orgb"));
    let r = post(
        &app,
        "/dd/api/juror/score",
        &ja[0],
        json!({"team_id": tb[0], "values": values(&js, 5), "op_id": "op-cross-001"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let (n,): (i64,) = sqlx::query_as("select count(*) from dd_scores")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    // public screens are per org; unknown slug 404
    assert!(get(&app, "/dd/api/o/orgb/state", "")
        .await
        .body
        .contains("orgb DemoDay"));
    assert_eq!(
        get(&app, "/dd/api/o/nope/state", "").await.status,
        StatusCode::NOT_FOUND
    );
    // A's coordinator is not a controller of B's projector
    assert_eq!(
        get(&app, "/dd/api/o/orgb/state", &a.coord).await.json()["can_control"],
        false
    );
    assert_eq!(
        post(&app, "/dd/api/o/orgb/slide", &a.coord, json!({"delta": 1}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // archive B's programme: read-only for the coordinator, juror and team sessions end
    let r = post(
        &app,
        "/dd/api/juror/score",
        &jb[0],
        json!({"team_id": tb[0], "values": values(&js, 5), "op_id": "op-before-arch"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    app::ssr::svc::admin::set_program_status(&db.pool, &b.ctx, b.program, true)
        .await
        .unwrap();
    let st = get(&app, "/dd/api/admin/state", &b.coord).await;
    assert_eq!(st.status, StatusCode::OK);
    assert_eq!(st.json()["archived"], true);
    assert_eq!(st.json()["results"]["ranking"][0]["n"], 1);
    for (path, body) in [
        ("/dd/api/admin/teams/save", json!({"name": "new"})),
        ("/dd/api/admin/timer", json!({"action": "pitch"})),
        ("/dd/api/admin/settings", json!({"pitch_sec": 200})),
        ("/dd/api/admin/reveal", json!({"op": "enable"})),
        ("/dd/api/admin/jurors/add", json!({})),
    ] {
        let r = post(&app, path, &b.coord, body).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{path}");
        assert_eq!(r.json()["error"], "dd.err.archived");
    }
    assert_eq!(
        get(&app, "/dd/api/juror/state", &jb[0]).await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = post(
        &app,
        "/dd/api/juror/score",
        &jb[0],
        json!({"team_id": tb[0], "values": values(&js, 6), "op_id": "op-after-arch"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        get(&app, "/dd/api/o/orgb/state", "").await.status,
        StatusCode::NOT_FOUND
    );
    // exports of the archive still work
    assert_eq!(
        get(&app, "/dd/api/admin/results.xlsx", &b.coord)
            .await
            .status,
        StatusCode::OK
    );
    // the other org is untouched
    assert_eq!(
        get(&app, "/dd/api/juror/state", &ja[0]).await.status,
        StatusCode::OK
    );
    db.drop().await;
}

#[tokio::test]
async fn websocket_audiences_and_resync() {
    let db = TestDb::new().await;
    let app = server::build_app(state(&db.pool));
    let a = org(&db.pool, "wsa").await;
    let b = org(&db.pool, "wsb").await;
    let (ta, ja) = demoday(&app, &a, 2, 1).await;
    let (_tb, jb) = demoday(&app, &b, 1, 1).await;
    let addr = serve(app.clone()).await;

    let mut screen = ws_connect(addr, "o=wsa", "").await;
    let hello = next_msg(&mut screen, 3000).await.unwrap();
    assert_eq!(hello["t"], "hello");
    assert_eq!(hello["can_control"], false);
    let mut admin = ws_connect(addr, "as=admin", &a.coord).await;
    assert_eq!(next_msg(&mut admin, 3000).await.unwrap()["t"], "hello");
    let mut juror_a = ws_connect(addr, "as=juror", &ja[0]).await;
    assert_eq!(next_msg(&mut juror_a, 3000).await.unwrap()["t"], "hello");
    let mut juror_b = ws_connect(addr, "as=juror", &jb[0]).await;
    assert_eq!(next_msg(&mut juror_b, 3000).await.unwrap()["t"], "hello");
    // the admin sees the juror come online
    let mut seen = false;
    while let Some(p) = wait_for(&mut admin, "presence", 3000).await {
        if !p["online"].as_array().unwrap().is_empty() {
            seen = true;
            break;
        }
    }
    assert!(seen, "juror presence");

    post(
        &app,
        "/dd/api/admin/stage/team",
        &a.coord,
        json!({"team_id": ta[0]}),
    )
    .await;
    post(
        &app,
        "/dd/api/admin/timer",
        &a.coord,
        json!({"action": "pitch"}),
    )
    .await;
    let m = wait_for(&mut screen, "stage", 3000).await.unwrap();
    assert_eq!(m["stage"]["team"]["id"], ta[0]);
    assert!(wait_for(&mut juror_a, "stage", 3000).await.is_some());
    // another org's juror hears nothing about org A
    assert!(wait_for(&mut juror_b, "stage", 500).await.is_none());

    // a score: the admin is told to refetch results, the projector is not
    let js = get(&app, "/dd/api/juror/state", &ja[0]).await.json();
    post(
        &app,
        "/dd/api/juror/score",
        &ja[0],
        json!({"team_id": ta[0], "values": values(&js, 5), "op_id": "op-ws-000001"}),
    )
    .await;
    assert!(wait_for(&mut admin, "results", 3000).await.is_some());
    assert!(wait_for(&mut screen, "results", 500).await.is_none());
    // juror draft progress reaches the admin only (counts, never values)
    use futures_util::SinkExt;
    juror_a
        .send(tokio_tungstenite::tungstenite::Message::Text(
            json!({"t": "progress", "team_id": ta[1], "filled": 3})
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let pr = wait_for(&mut admin, "progress", 3000).await.unwrap();
    assert_eq!(pr["filled"], 3);
    // reconnect = full state again (hello carries the current stage)
    drop(screen);
    let mut screen2 = ws_connect(addr, "o=wsa", "").await;
    let h2 = next_msg(&mut screen2, 3000).await.unwrap();
    assert_eq!(h2["stage"]["team"]["id"], ta[0]);
    assert_eq!(h2["stage"]["timer"]["running"], true);
    // juror sockets need a session; a forged origin is refused
    let bad = tokio_tungstenite::connect_async(format!("ws://{addr}/dd/ws?as=juror")).await;
    assert!(bad.is_err());
    db.drop().await;
}

/// The DemoDay result feeds the programme ranking with the DemoDay weight.
#[tokio::test]
async fn programme_ranking_uses_demoday_weight() {
    let db = TestDb::new().await;
    let app = server::build_app(state(&db.pool));
    let o = org(&db.pool, "rank").await;
    for n in ["Alfa", "Beta", "Qamma"] {
        sqlx::query("insert into teams (program_id, name) values ($1, $2)")
            .bind(o.program)
            .bind(n)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    let (_, jurors) = demoday(&app, &o, 0, 3).await;
    let r = post(&app, "/dd/api/admin/teams/import", &o.coord, json!({})).await;
    assert_eq!(r.json()["added"], 3);
    let st = get(&app, "/dd/api/admin/state", &o.coord).await.json();
    let ids: Vec<(i64, String)> = st["teams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["id"].as_i64().unwrap(),
                t["name"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    // entry scores off: DemoDay average only (max 50); Beta 50, Alfa 30, Qamma unscored
    post(
        &app,
        "/dd/api/admin/settings",
        &o.coord,
        json!({"include_entry": false}),
    )
    .await;
    let js = get(&app, "/dd/api/juror/state", &jurors[0]).await.json();
    for (i, j) in jurors.iter().enumerate() {
        for (id, name) in &ids {
            let v = match name.as_str() {
                "Beta" => 10,
                "Alfa" => 6,
                _ => continue,
            };
            let r = post(&app, "/dd/api/juror/score", j, json!({"team_id": id, "values": values(&js, v), "op_id": format!("rank-{i}-{id}-x")})).await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        }
    }
    sqlx::query("update programs set weights = '{\"module_xp\":0,\"task_quality\":0,\"on_time\":0,\"demoday\":1}' where id = $1")
        .bind(o.program)
        .execute(&db.pool)
        .await
        .unwrap();
    let f = app::ssr::svc::facts::Facts::load(&db.pool, o.program)
        .await
        .unwrap();
    let rk = f.rank_teams();
    let by: std::collections::HashMap<String, (usize, f64)> = rk
        .iter()
        .map(|r| (r.name.clone(), (r.place, r.breakdown.score)))
        .collect();
    // Alfa: 5+6+6+6+6+5 = 34 of 50 -> 68 points; Beta 50/50 -> 100
    assert_eq!(by["Beta"], (1, 100.0));
    assert_eq!(by["Alfa"].0, 2);
    assert!((by["Alfa"].1 - 68.0).abs() < 1e-9, "{:?}", by["Alfa"]);
    assert_eq!(by["Qamma"].1, 0.0);
    db.drop().await;
}
