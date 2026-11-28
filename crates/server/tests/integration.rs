//! Integration tests against a throwaway PostgreSQL database per test
//! (created in the cluster from TEST_DATABASE_URL and dropped afterwards).
//!
//! Run: TEST_DATABASE_URL=postgres://munsifim@127.0.0.1:5460/munsifim_test cargo test -p server

use app::ssr::auth::{self, AuthCtx};
use app::ssr::svc::{self, facts::Facts};
use app::ssr::{AppError, AppState};
use app::types::ScoreInput;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use tower::ServiceExt;

const PW: &str = "test-password-1";

struct TestDb {
    pool: PgPool,
    name: String,
    admin_url: String,
}

impl TestDb {
    async fn new() -> TestDb {
        let base = std::env::var("TEST_DATABASE_URL")
            .unwrap_or_else(|_| "postgres://munsifim@127.0.0.1:5460/munsifim_test".into());
        let name = format!("munsifim_t_{}", uuid::Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&base)
            .await
            .expect("connect TEST_DATABASE_URL");
        sqlx::query(&format!("create database {name}"))
            .execute(&mut admin)
            .await
            .unwrap();
        let (prefix, _) = base.rsplit_once('/').unwrap();
        let url = format!("{prefix}/{name}");
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&url)
            .await
            .unwrap();
        server::migrate(&pool).await.unwrap();
        TestDb {
            pool,
            name,
            admin_url: base,
        }
    }

    async fn drop(self) {
        self.pool.close().await;
        if let Ok(mut admin) = PgConnection::connect(&self.admin_url).await {
            let _ = sqlx::query(&format!(
                "drop database if exists {} with (force)",
                self.name
            ))
            .execute(&mut admin)
            .await;
        }
    }
}

async fn ctx(pool: &PgPool, user: &str, pw: &str) -> AuthCtx {
    let (token, _) = svc::account::login(pool, user, pw)
        .await
        .unwrap_or_else(|e| panic!("login {user}: {e:?}"));
    auth::resolve(pool, &token).await.unwrap().unwrap()
}

/// Refresh a context (programme may have changed in the session).
async fn refresh(pool: &PgPool, c: &AuthCtx) -> AuthCtx {
    // resolve needs the raw token; logging in again is simpler for tests
    let (username,): (String,) = sqlx::query_as("select username from users where id = $1")
        .bind(c.user_id)
        .fetch_one(pool)
        .await
        .unwrap();
    let mut n = ctx(pool, &username, PW).await;
    if let Some(p) = c.program_id {
        svc::account::switch_program(pool, &n, p).await.unwrap();
        n.program_id = Some(p);
    }
    n
}

struct World {
    root: AuthCtx,
    coord: AuthCtx,
    program: i64,
    team_a: i64,
    team_b: i64,
    mentor: AuthCtx,
    p1: AuthCtx,
    p2: AuthCtx,
    p3: AuthCtx,
}

/// One org with a programme, two teams, a mentor assigned to team A and
/// three participants (p1, p2 in team A; p3 in team B).
async fn world(pool: &PgPool, slug: &str) -> World {
    svc::account::ensure_root(pool, "root", PW).await.unwrap();
    let root = ctx(pool, "root", PW).await;
    svc::account::root_create_org(
        pool,
        &root,
        &format!("Org {slug}"),
        slug,
        "Coord",
        &format!("{slug}-coord"),
        PW,
    )
    .await
    .unwrap();
    let coord = ctx(pool, &format!("{slug}-coord"), PW).await;
    let program = svc::admin::create_program(
        pool,
        &coord,
        "Programme",
        "incubation",
        "2026-09-01",
        "2026-12-31",
    )
    .await
    .unwrap();
    let coord = refresh(
        pool,
        &AuthCtx {
            program_id: Some(program),
            ..coord
        },
    )
    .await;
    let team_a = svc::admin::create_team(pool, &coord, "Alpha")
        .await
        .unwrap();
    let team_b = svc::admin::create_team(pool, &coord, "Beta").await.unwrap();
    let inv_a = svc::admin::create_invite(pool, &coord, "participant", Some(team_a), 10)
        .await
        .unwrap();
    let inv_b = svc::admin::create_invite(pool, &coord, "participant", Some(team_b), 10)
        .await
        .unwrap();
    let inv_m = svc::admin::create_invite(pool, &coord, "mentor", Some(team_a), 1)
        .await
        .unwrap();
    for (code, u, n) in [
        (&inv_a, format!("{slug}-p1"), "Aysel"),
        (&inv_a, format!("{slug}-p2"), "Bəhruz"),
        (&inv_b, format!("{slug}-p3"), "Cavid"),
        (&inv_m, format!("{slug}-mentor"), "Mentor"),
    ] {
        svc::account::join(pool, code, n, &u, PW).await.unwrap();
    }
    World {
        mentor: ctx(pool, &format!("{slug}-mentor"), PW).await,
        p1: ctx(pool, &format!("{slug}-p1"), PW).await,
        p2: ctx(pool, &format!("{slug}-p2"), PW).await,
        p3: ctx(pool, &format!("{slug}-p3"), PW).await,
        root,
        coord,
        program,
        team_a,
        team_b,
    }
}

/// Track + three modules: m1 (topics) -> m2 (quiz) -> m3 (practical).
async fn small_map(pool: &PgPool, c: &AuthCtx) -> (i64, i64, i64) {
    let tr = svc::admin::add_track(pool, c, "Track").await.unwrap();
    let m1 = svc::admin::save_module(pool, c, None, tr, "Problem", "", 100, 0, 0, "none")
        .await
        .unwrap();
    let m2 = svc::admin::save_module(pool, c, None, tr, "Quiz", "", 100, 1, 0, "quiz")
        .await
        .unwrap();
    let m3 = svc::admin::save_module(pool, c, None, tr, "Practical", "", 200, 2, 0, "practical")
        .await
        .unwrap();
    svc::admin::add_prereq(pool, c, m2, m1).await.unwrap();
    svc::admin::add_prereq(pool, c, m3, m2).await.unwrap();
    svc::admin::add_item(pool, c, m1, "topic", "T1", "", None, "", None)
        .await
        .unwrap();
    svc::admin::add_item(
        pool,
        c,
        m1,
        "material",
        "M1",
        "",
        Some("https://example.org".into()),
        "",
        None,
    )
    .await
    .unwrap();
    svc::admin::add_item(pool, c, m2, "quiz", "Q1", "", None, "a\nb\nc", Some(2))
        .await
        .unwrap();
    svc::admin::add_item(pool, c, m2, "quiz", "Q2", "", None, "x\ny", Some(1))
        .await
        .unwrap();
    (m1, m2, m3)
}

fn state(pool: &PgPool) -> AppState {
    AppState {
        leptos_options: server::leptos_options(),
        pool: pool.clone(),
        data_dir: std::env::temp_dir().join("munsifim-test-data"),
    }
}

async fn http(
    app: &axum::Router,
    req: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let body = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    (status, headers, String::from_utf8_lossy(&body).to_string())
}

fn form(uri: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
    let mut b = Request::post(uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::HOST, "127.0.0.1:3200")
        .header(header::ORIGIN, "http://127.0.0.1:3200");
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    b.body(Body::from(body.to_string())).unwrap()
}

fn get(uri: &str, cookie: Option<&str>) -> Request<Body> {
    let mut b = Request::get(uri).header(header::HOST, "127.0.0.1:3200");
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    b.body(Body::empty()).unwrap()
}

fn session_cookie(h: &axum::http::HeaderMap) -> String {
    h.get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.starts_with("msid="))
        .map(|v| v.split(';').next().unwrap().to_string())
        .expect("session cookie")
}

#[tokio::test]
async fn auth_http_login_guard_logout_csrf() {
    let db = TestDb::new().await;
    let w = world(&db.pool, "acme").await;
    let app = server::build_app(state(&db.pool));

    // wrong password: 400 with an i18n key, no cookie
    let (st, h, body) = http(
        &app,
        form("/api/login", "username=acme-p1&password=nope-nope", None),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(body.contains("err.bad_login"));
    assert!(h.get(header::SET_COOKIE).is_none());

    // right password: cookie is HttpOnly + SameSite and the landing path is returned
    let (st, h, body) = http(
        &app,
        form(
            "/api/login",
            &format!("username=acme-p1&password={PW}"),
            None,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert!(body.contains("/home"));
    let raw = h
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(raw.contains("HttpOnly") && raw.contains("SameSite=Lax"));
    let cookie = session_cookie(&h);

    // guarded pages
    let (st, h, _) = http(&app, get("/home", None)).await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    assert_eq!(h.get(header::LOCATION).unwrap(), "/login");
    let (st, _, html) = http(&app, get("/home", Some(&cookie))).await;
    assert_eq!(st, StatusCode::OK);
    assert!(html.contains("Bu həftə"));
    let (st, h, _) = http(&app, get("/panel", Some(&cookie))).await;
    assert_eq!(
        st,
        StatusCode::SEE_OTHER,
        "participant must not open /admin"
    );
    assert_eq!(h.get(header::LOCATION).unwrap(), "/home");
    let (st, _, _) = http(&app, get("/export/ranking.csv", Some(&cookie))).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // cross-site POST is rejected before reaching the handler
    let mut req = form("/api/start_task", "task_id=1", Some(&cookie));
    req.headers_mut()
        .insert(header::ORIGIN, "https://evil.example".parse().unwrap());
    let (st, _, _) = http(&app, req).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // server function without a session
    let (st, _, body) = http(&app, form("/api/home", "", None)).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{body}");

    // logout kills the session
    let (st, _, _) = http(&app, form("/logout", "", Some(&cookie))).await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let (st, _, _) = http(&app, get("/home", Some(&cookie))).await;
    assert_eq!(st, StatusCode::SEE_OTHER);

    // coordinator lands on the dashboard; root on the platform page
    let (_, _, body) = http(
        &app,
        form(
            "/api/login",
            &format!("username=acme-coord&password={PW}"),
            None,
        ),
    )
    .await;
    assert!(body.contains("/panel"));
    let (_, _, body) = http(
        &app,
        form("/api/login", &format!("username=root&password={PW}"), None),
    )
    .await;
    assert!(body.contains("/root"));

    // password change closes other sessions
    let other = ctx(&db.pool, "acme-p2", PW).await;
    let current = ctx(&db.pool, "acme-p2", PW).await;
    assert!(
        svc::account::change_password(&db.pool, &current, "wrong", "new-password-2")
            .await
            .is_err()
    );
    assert_eq!(
        svc::account::change_password(&db.pool, &current, PW, "short").await,
        Err(AppError::Bad("err.password_short"))
    );
    svc::account::change_password(&db.pool, &current, PW, "new-password-2")
        .await
        .unwrap();
    let (n,): (i64,) = sqlx::query_as("select count(*) from sessions where id = $1")
        .bind(&other.session_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    let _ = w;
    db.drop().await;
}

#[tokio::test]
async fn org_isolation_returns_not_found() {
    let db = TestDb::new().await;
    let a = world(&db.pool, "orga").await;
    let b = world(&db.pool, "orgb").await;
    let (bm1, _, _) = small_map(&db.pool, &b.coord).await;
    let btask = svc::admin::create_task(
        &db.pool, &b.coord, "B task", "", "all", "", 1.0, None, "any",
    )
    .await
    .unwrap();
    let p = &db.pool;
    let ca = &a.coord;

    assert_eq!(
        svc::learn::module_page(p, ca, bm1).await.unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::tasks::task_page(p, ca, btask).await.unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::learn::team_page(p, ca, Some(b.team_a))
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::account::switch_program(p, ca, b.program)
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::admin::add_prereq(p, ca, bm1, bm1).await.unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::admin::create_task(
            p,
            ca,
            "x",
            "",
            &format!("team:{}", b.team_a),
            "",
            1.0,
            None,
            "any"
        )
        .await
        .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::admin::create_task(
            p,
            ca,
            "x",
            "",
            &format!("user:{}", b.p1.user_id),
            "",
            1.0,
            None,
            "any"
        )
        .await
        .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::admin::set_member_team(p, ca, b.p1.user_id, None)
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::admin::assign_mentor(p, ca, b.mentor.user_id, a.team_a, true)
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::learn::profile(p, ca, Some(b.p1.user_id))
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::admin::remove_item(p, ca, 1).await.unwrap_err(),
        AppError::NotFound
    );
    // a participant of A cannot hand in B's task
    assert_eq!(
        svc::tasks::create_submission(p, &a.p1, btask, Some("https://x.org".into()), None, None)
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    // dashboards only show own data
    let da = svc::admin::dashboard(p, ca).await.unwrap();
    assert_eq!(da.modules, 0);
    assert_eq!(da.tasks, 0);
    assert_eq!(da.participants, 3);
    // coordinators are not root
    assert_eq!(
        svc::account::root_orgs(p, ca).await.unwrap_err(),
        AppError::Forbidden
    );
    assert_eq!(svc::account::root_orgs(p, &a.root).await.unwrap().len(), 2);

    // over HTTP the server function answers 404 as well
    let app = server::build_app(state(p));
    let (_, h, _) = http(
        &app,
        form(
            "/api/login",
            &format!("username=orga-coord&password={PW}"),
            None,
        ),
    )
    .await;
    let cookie = session_cookie(&h);
    let (st, _, body) = http(
        &app,
        form("/api/team", &format!("team_id={}", b.team_a), Some(&cookie)),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
    let (st, _, _) = http(
        &app,
        form("/api/module", &format!("id={bm1}"), Some(&cookie)),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // deactivated org: sessions closed and login refused
    svc::account::root_set_org_active(p, &a.root, b.coord.org_id.unwrap(), false)
        .await
        .unwrap();
    assert!(auth::resolve(p, "nope").await.unwrap().is_none());
    assert!(svc::account::login(p, "orgb-coord", PW).await.is_err());
    db.drop().await;
}

#[tokio::test]
async fn roles_participant_mentor_coordinator() {
    let db = TestDb::new().await;
    let w = world(&db.pool, "roles").await;
    let p = &db.pool;
    let rubric = svc::admin::create_rubric(p, &w.coord, "R", "Quality | 5 | 1")
        .await
        .unwrap();
    let task = svc::admin::create_task(
        p,
        &w.coord,
        "Team task",
        "",
        "all",
        "",
        1.0,
        Some(rubric),
        "any",
    )
    .await
    .unwrap();
    let sa =
        svc::tasks::create_submission(p, &w.p1, task, Some("https://a.example".into()), None, None)
            .await
            .unwrap();
    let sb = svc::tasks::create_submission(p, &w.p3, task, None, Some("text".into()), None)
        .await
        .unwrap();

    // participants cannot review, see the dashboard or edit the map
    assert_eq!(
        svc::review::review_queue(p, &w.p1).await.unwrap_err(),
        AppError::Forbidden
    );
    assert_eq!(
        svc::review::submit_review(
            p,
            &w.p1,
            sa,
            vec![ScoreInput {
                criterion_id: 1,
                score: 5
            }],
            String::new(),
            true
        )
        .await
        .unwrap_err(),
        AppError::Forbidden
    );
    assert_eq!(
        svc::admin::dashboard(p, &w.p1).await.unwrap_err(),
        AppError::Forbidden
    );
    assert_eq!(
        svc::admin::add_track(p, &w.p1, "x").await.unwrap_err(),
        AppError::Forbidden
    );
    // mentors cannot run coordinator actions either
    assert_eq!(
        svc::admin::create_team(p, &w.mentor, "x")
            .await
            .unwrap_err(),
        AppError::Forbidden
    );

    // the mentor sees only the assigned team
    let q = svc::review::review_queue(p, &w.mentor).await.unwrap();
    assert_eq!(q.teams.len(), 1);
    assert_eq!(q.teams[0].0, w.team_a);
    assert!(q.waiting.iter().any(|i| i.submission_id == sa));
    assert!(!q.waiting.iter().any(|i| i.submission_id == sb));
    assert_eq!(
        svc::review::review_page(p, &w.mentor, sb)
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert_eq!(
        svc::learn::team_page(p, &w.mentor, Some(w.team_b))
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert!(svc::learn::team_page(p, &w.mentor, Some(w.team_a))
        .await
        .is_ok());
    assert_eq!(
        svc::learn::profile(p, &w.mentor, Some(w.p3.user_id))
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    // a participant cannot open another team's submission file / review page
    assert_eq!(
        svc::tasks::submission_access(p, &w.p3, sa)
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    assert!(
        svc::tasks::submission_access(p, &w.p2, sa).await.is_ok(),
        "team mate sees team hand-in"
    );

    // the coordinator sees everything
    let q = svc::review::review_queue(p, &w.coord).await.unwrap();
    assert_eq!(q.waiting.len(), 2);
    let crit: (i64,) = sqlx::query_as("select id from rubric_criteria where rubric_id = $1")
        .bind(rubric)
        .fetch_one(p)
        .await
        .unwrap();
    svc::review::submit_review(
        p,
        &w.mentor,
        sa,
        vec![ScoreInput {
            criterion_id: crit.0,
            score: 4,
        }],
        "ok".into(),
        true,
    )
    .await
    .unwrap();
    // double review of the same version is refused
    assert_eq!(
        svc::review::submit_review(
            p,
            &w.coord,
            sa,
            vec![ScoreInput {
                criterion_id: crit.0,
                score: 4
            }],
            "".into(),
            true
        )
        .await
        .unwrap_err(),
        AppError::Bad("err.bad_transition")
    );
    db.drop().await;
}

#[tokio::test]
async fn knowledge_map_unlock_quiz_practical() {
    let db = TestDb::new().await;
    let w = world(&db.pool, "map").await;
    let p = &db.pool;
    let (m1, m2, m3) = small_map(p, &w.coord).await;

    // cycles are refused
    assert_eq!(
        svc::admin::add_prereq(p, &w.coord, m1, m3)
            .await
            .unwrap_err(),
        AppError::Bad("err.cycle")
    );

    let map = svc::learn::map_data(p, &w.p1).await.unwrap();
    let st = |id: i64, m: &app::types::MapData| {
        m.modules.iter().find(|x| x.id == id).unwrap().state.clone()
    };
    assert_eq!(st(m1, &map), "open");
    assert_eq!(st(m2, &map), "locked");
    assert_eq!(st(m3, &map), "locked");

    // locked module cannot be acted on
    let items: Vec<(i64, String)> =
        sqlx::query_as("select id, kind from module_items where module_id = $1 order by position")
            .bind(m2)
            .fetch_all(p)
            .await
            .unwrap();
    assert_eq!(
        svc::learn::submit_quiz(p, &w.p1, m2, vec![Some(1), Some(0)])
            .await
            .unwrap_err(),
        AppError::Bad("err.module_locked")
    );
    let _ = items;

    // m1: must mark all topics before finishing
    assert_eq!(
        svc::learn::complete_module(p, &w.p1, m1).await.unwrap_err(),
        AppError::Bad("err.items_left")
    );
    let m1_items: Vec<(i64,)> = sqlx::query_as("select id from module_items where module_id = $1")
        .bind(m1)
        .fetch_all(p)
        .await
        .unwrap();
    for (i,) in &m1_items {
        svc::learn::mark_item(p, &w.p1, *i, true).await.unwrap();
    }
    assert_eq!(
        svc::learn::map_data(p, &w.p1)
            .await
            .unwrap()
            .modules
            .iter()
            .find(|x| x.id == m1)
            .unwrap()
            .state,
        "in_progress"
    );
    svc::learn::complete_module(p, &w.p1, m1).await.unwrap();
    let map = svc::learn::map_data(p, &w.p1).await.unwrap();
    assert_eq!(st(m1, &map), "done");
    assert_eq!(st(m2, &map), "open");
    assert_eq!(map.xp, 100);
    // other learners are unaffected
    assert_eq!(
        st(m2, &svc::learn::map_data(p, &w.p2).await.unwrap()),
        "locked"
    );

    // quiz: answers are graded on the server, the key never reaches the client
    let page = svc::learn::module_page(p, &w.p1, m2).await.unwrap();
    assert_eq!(page.items.iter().filter(|i| i.kind == "quiz").count(), 2);
    assert!(!serde_json::to_string(&page).unwrap().contains("answer"));
    let s = svc::learn::submit_quiz(p, &w.p1, m2, vec![Some(0), Some(1)])
        .await
        .unwrap();
    assert_eq!(s, 0.0);
    assert_eq!(
        st(m2, &svc::learn::map_data(p, &w.p1).await.unwrap()),
        "in_progress"
    );
    let s = svc::learn::submit_quiz(p, &w.p1, m2, vec![Some(1), Some(0)])
        .await
        .unwrap();
    assert_eq!(s, 1.0);
    let map = svc::learn::map_data(p, &w.p1).await.unwrap();
    assert_eq!(st(m2, &map), "done");
    assert_eq!(st(m3, &map), "open");

    // practical: pending until a mentor verifies
    assert_eq!(
        svc::learn::submit_practical(p, &w.p1, m3, "  ".into(), None)
            .await
            .unwrap_err(),
        AppError::Bad("err.text_required")
    );
    svc::learn::submit_practical(
        p,
        &w.p1,
        m3,
        "Did it".into(),
        Some("https://example.org/x".into()),
    )
    .await
    .unwrap();
    assert_eq!(
        st(m3, &svc::learn::map_data(p, &w.p1).await.unwrap()),
        "pending"
    );
    assert_eq!(
        svc::learn::submit_practical(p, &w.p1, m3, "again".into(), None)
            .await
            .unwrap_err(),
        AppError::Bad("err.module_finished")
    );
    // p3 is not in the mentor's team, p1 is
    let q = svc::review::review_queue(p, &w.mentor).await.unwrap();
    assert_eq!(q.practicals.len(), 1);
    svc::review::verify_practical(p, &w.mentor, w.p1.user_id, m3, true)
        .await
        .unwrap();
    let map = svc::learn::map_data(p, &w.p1).await.unwrap();
    assert_eq!(st(m3, &map), "done");
    assert_eq!(map.xp, 400);
    // skills/profile include the finished modules
    let prof = svc::learn::profile(p, &w.p1, None).await.unwrap();
    assert_eq!(prof.modules_done.len(), 3);
    assert!(prof.badges.iter().any(|b| b == "badge.first_module"));
    db.drop().await;
}

#[tokio::test]
async fn task_submission_review_ranking_flow() {
    let db = TestDb::new().await;
    let w = world(&db.pool, "flow").await;
    let p = &db.pool;
    let rubric =
        svc::admin::create_rubric(p, &w.coord, "Startup", "Problem | 5 | 2\nEvidence | 5 | 1")
            .await
            .unwrap();
    let crit: Vec<(i64,)> =
        sqlx::query_as("select id from rubric_criteria where rubric_id = $1 order by position")
            .bind(rubric)
            .fetch_all(p)
            .await
            .unwrap();
    let past = (chrono::Utc::now() - chrono::Duration::days(2))
        .with_timezone(&svc::tz())
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let future = (chrono::Utc::now() + chrono::Duration::days(5))
        .with_timezone(&svc::tz())
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let team_task = svc::admin::create_task(
        p,
        &w.coord,
        "Interviews",
        "",
        "all",
        &future,
        2.0,
        Some(rubric),
        "link",
    )
    .await
    .unwrap();
    let late_task =
        svc::admin::create_task(p, &w.coord, "Overdue", "", "all", &past, 1.0, None, "any")
            .await
            .unwrap();
    let solo = svc::admin::create_task(
        p,
        &w.coord,
        "Solo",
        "",
        &format!("user:{}", w.p2.user_id),
        "",
        1.0,
        None,
        "text",
    )
    .await
    .unwrap();

    // only the assignee sees an individual task
    assert_eq!(
        svc::tasks::task_page(p, &w.p1, solo).await.unwrap_err(),
        AppError::NotFound
    );
    assert!(svc::tasks::task_page(p, &w.p2, solo).await.is_ok());

    // status machine: assigned -> in_progress -> submitted
    assert_eq!(
        svc::tasks::task_page(p, &w.p1, team_task)
            .await
            .unwrap()
            .status,
        "assigned"
    );
    svc::tasks::start_task(p, &w.p1, team_task).await.unwrap();
    assert_eq!(
        svc::tasks::start_task(p, &w.p2, team_task)
            .await
            .unwrap_err(),
        AppError::Bad("err.bad_transition")
    );
    assert_eq!(
        svc::tasks::task_page(p, &w.p2, team_task)
            .await
            .unwrap()
            .status,
        "in_progress",
        "team status is shared"
    );
    // link tasks need a valid link
    assert_eq!(
        svc::tasks::create_submission(p, &w.p1, team_task, None, Some("text".into()), None)
            .await
            .unwrap_err(),
        AppError::Bad("err.link_required")
    );
    assert_eq!(
        svc::tasks::create_submission(
            p,
            &w.p1,
            team_task,
            Some("javascript:alert(1)".into()),
            None,
            None
        )
        .await
        .unwrap_err(),
        AppError::Bad("err.bad_url")
    );
    let s1 = svc::tasks::create_submission(
        p,
        &w.p1,
        team_task,
        Some("https://docs.example/v1".into()),
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        svc::tasks::task_page(p, &w.p2, team_task)
            .await
            .unwrap()
            .status,
        "submitted"
    );
    assert_eq!(
        svc::tasks::create_submission(
            p,
            &w.p2,
            team_task,
            Some("https://docs.example/v1b".into()),
            None,
            None
        )
        .await
        .unwrap_err(),
        AppError::Bad("err.bad_transition")
    );

    // review: revise needs a comment; scores are validated against the rubric
    let scores = |a: i32, b: i32| {
        vec![
            ScoreInput {
                criterion_id: crit[0].0,
                score: a,
            },
            ScoreInput {
                criterion_id: crit[1].0,
                score: b,
            },
        ]
    };
    assert_eq!(
        svc::review::submit_review(p, &w.mentor, s1, scores(2, 2), "".into(), false)
            .await
            .unwrap_err(),
        AppError::Bad("err.comment_required")
    );
    assert_eq!(
        svc::review::submit_review(p, &w.mentor, s1, scores(9, 2), "x".into(), false)
            .await
            .unwrap_err(),
        AppError::Bad("err.score_range")
    );
    assert_eq!(
        svc::review::submit_review(
            p,
            &w.mentor,
            s1,
            vec![ScoreInput {
                criterion_id: crit[0].0,
                score: 3
            }],
            "x".into(),
            false
        )
        .await
        .unwrap_err(),
        AppError::Bad("err.score_missing")
    );
    svc::review::submit_review(
        p,
        &w.mentor,
        s1,
        scores(2, 2),
        "More evidence".into(),
        false,
    )
    .await
    .unwrap();
    assert_eq!(
        svc::tasks::task_page(p, &w.p1, team_task)
            .await
            .unwrap()
            .status,
        "revise"
    );

    // version 2 and acceptance
    let s2 = svc::tasks::create_submission(
        p,
        &w.p2,
        team_task,
        Some("https://docs.example/v2".into()),
        None,
        None,
    )
    .await
    .unwrap();
    let page = svc::tasks::task_page(p, &w.p1, team_task).await.unwrap();
    assert_eq!(page.submissions.len(), 2);
    assert_eq!(page.submissions[0].version, 2);
    assert_eq!(page.submissions[1].reviews[0].decision, "revise");
    // old version can no longer be reviewed
    assert!(
        !svc::review::review_page(p, &w.mentor, s1)
            .await
            .unwrap()
            .can_review
    );
    svc::review::submit_review(p, &w.mentor, s2, scores(5, 2), "Good".into(), true)
        .await
        .unwrap();
    assert_eq!(
        svc::tasks::task_page(p, &w.p1, team_task)
            .await
            .unwrap()
            .status,
        "accepted"
    );
    assert_eq!(
        svc::tasks::create_submission(
            p,
            &w.p1,
            team_task,
            Some("https://docs.example/v3".into()),
            None,
            None
        )
        .await
        .unwrap_err(),
        AppError::Bad("err.bad_transition")
    );

    // ranking: quality = (2*5/5 + 1*2/5)/3 = 0.8, weighted 2 against the overdue task (0, weight 1)
    let r = svc::learn::ranking(p, &w.p1).await.unwrap();
    let row = |id: i64| r.people.iter().find(|x| x.id == id).unwrap().b.clone();
    let b1 = row(w.p1.user_id);
    assert!((b1.quality - (2.0 * 0.8) / 3.0).abs() < 1e-9, "{b1:?}");
    assert_eq!((b1.on_time_hits, b1.on_time_n), (1, 2));
    assert_eq!(
        row(w.p2.user_id).quality,
        b1.quality,
        "team mates share team task quality"
    );
    let b3 = row(w.p3.user_id);
    assert_eq!(b3.quality, 0.0);
    assert!(b1.score > b3.score);
    assert_eq!(r.people[0].place, 1);
    let team_a = r.teams.iter().find(|t| t.id == w.team_a).unwrap();
    let team_b = r.teams.iter().find(|t| t.id == w.team_b).unwrap();
    assert!(team_a.place < team_b.place);
    // breakdown parts add up to the score
    assert!((b1.xp_pts + b1.quality_pts + b1.on_time_pts + b1.demoday_pts - b1.score).abs() < 1e-9);

    // weights change the formula
    svc::admin::set_weights(
        p,
        &w.coord,
        app::types::Weights {
            module_xp: 0.0,
            task_quality: 1.0,
            on_time: 0.0,
            demoday: 0.0,
        },
    )
    .await
    .unwrap();
    let r = svc::learn::ranking(p, &w.p1).await.unwrap();
    let b1 = r
        .people
        .iter()
        .find(|x| x.id == w.p1.user_id)
        .unwrap()
        .b
        .clone();
    assert!((b1.score - 100.0 * (1.6 / 3.0)).abs() < 1e-6);
    assert_eq!(
        svc::admin::set_weights(
            p,
            &w.coord,
            app::types::Weights {
                module_xp: 0.0,
                task_quality: 0.0,
                on_time: 0.0,
                demoday: 0.0
            }
        )
        .await
        .unwrap_err(),
        AppError::Bad("err.bad_weights")
    );

    // dashboard: overdue tasks flag both teams; csv export lists everyone
    let d = svc::admin::dashboard(p, &w.coord).await.unwrap();
    assert!(d
        .at_risk
        .iter()
        .any(|r| r.reason == "risk.overdue" && r.id == w.team_b));
    let csv = svc::admin::ranking_csv(p, &w.coord).await.unwrap();
    assert!(csv.starts_with("type,place,name"));
    assert_eq!(csv.lines().count(), 1 + 3 + 2);
    assert!(csv.contains("\"Aysel\""));
    // milestone gate needs the accepted task
    let ms = svc::admin::create_milestone(p, &w.coord, "Gate", &[], &[team_task])
        .await
        .unwrap();
    assert_eq!(
        svc::learn::approve_gate(p, &w.coord, ms, w.team_b)
            .await
            .unwrap_err(),
        AppError::Bad("err.gate_blocked")
    );
    svc::learn::approve_gate(p, &w.coord, ms, w.team_a)
        .await
        .unwrap();
    let t = svc::learn::team_page(p, &w.p1, None).await.unwrap();
    assert_eq!(t.gates[0].state, "approved");
    assert_eq!(
        svc::learn::approve_gate(p, &w.p1, ms, w.team_a)
            .await
            .unwrap_err(),
        AppError::Forbidden
    );
    let _ = late_task;
    db.drop().await;
}

#[tokio::test]
async fn invites_and_archived_programmes() {
    let db = TestDb::new().await;
    let w = world(&db.pool, "inv").await;
    let p = &db.pool;
    let code = svc::admin::create_invite(p, &w.coord, "participant", Some(w.team_b), 1)
        .await
        .unwrap();
    let info = svc::account::invite_info(p, &code.to_lowercase())
        .await
        .unwrap();
    assert_eq!(info.team.as_deref(), Some("Beta"));
    assert_eq!(
        svc::account::join(p, &code, "X", "inv-p1", PW)
            .await
            .unwrap_err(),
        AppError::Conflict("err.username_taken")
    );
    svc::account::join(p, &code, "Yeni", "inv-new", PW)
        .await
        .unwrap();
    assert_eq!(
        svc::account::join(p, &code, "Z", "inv-z", PW)
            .await
            .unwrap_err(),
        AppError::NotFound,
        "max uses reached"
    );
    assert_eq!(
        svc::account::join(p, "NOPE", "Z", "inv-z", PW)
            .await
            .unwrap_err(),
        AppError::NotFound
    );
    let n = ctx(p, "inv-new", PW).await;
    assert_eq!(
        svc::learn::team_page(p, &n, None).await.unwrap().id,
        w.team_b
    );

    // archived programme is read-only
    svc::admin::set_program_status(p, &w.coord, w.program, true)
        .await
        .unwrap();
    let c = refresh(p, &w.coord).await;
    assert!(c.program_archived);
    assert_eq!(
        svc::admin::add_track(p, &c, "x").await.unwrap_err(),
        AppError::Bad("err.archived")
    );
    assert!(svc::admin::dashboard(p, &c).await.is_ok());
    let _ = (w.p1, w.root);
    db.drop().await;
}

#[tokio::test]
async fn demo_seed_builds_a_consistent_programme() {
    let db = TestDb::new().await;
    let p = &db.pool;
    svc::account::ensure_root(p, "root", PW).await.unwrap();
    server::seed::seed(p, PW).await.unwrap();
    // idempotent
    server::seed::seed(p, PW).await.unwrap();
    let c = ctx(p, "koordinator", PW).await;
    let d = svc::admin::dashboard(p, &c).await.unwrap();
    assert_eq!(
        (d.participants, d.teams, d.mentors, d.modules, d.tasks),
        (24, 6, 3, 12, 15)
    );
    let f = Facts::load(p, c.program_id.unwrap()).await.unwrap();
    assert_eq!(f.rank_people().len(), 24);
    let r = svc::learn::ranking(p, &c).await.unwrap();
    assert!(r
        .people
        .windows(2)
        .all(|w| w[0].b.score >= w[1].b.score - 1e-9));
    let m = ctx(p, "mentor.rauf", PW).await;
    let q = svc::review::review_queue(p, &m).await.unwrap();
    assert_eq!(q.teams.len(), 2);
    let part = ctx(p, "aysel.m", PW).await;
    assert!(svc::learn::home(p, &part).await.is_ok());
    assert!(
        svc::learn::profile(p, &part, None)
            .await
            .unwrap()
            .skills
            .len()
            == 6
    );
    db.drop().await;
}

#[tokio::test]
async fn f2_editing_isolation_notifications_public_board() {
    use app::types::CriterionInput;
    let db = TestDb::new().await;
    let p = &db.pool;
    let a = world(p, "fa").await;
    let b = world(p, "fb").await;
    let (am1, am2, _) = small_map(p, &a.coord).await;
    let (bm1, bm2, _) = small_map(p, &b.coord).await;
    let ca = &a.coord;
    let cb = &b.coord;
    let btrack: (i64,) = sqlx::query_as("select track_id from modules where id = $1")
        .bind(bm1)
        .fetch_one(p)
        .await
        .unwrap();
    let bitem: (i64,) = sqlx::query_as("select id from module_items where module_id = $1 limit 1")
        .bind(bm1)
        .fetch_one(p)
        .await
        .unwrap();
    let brub = svc::admin::save_rubric(
        p,
        cb,
        None,
        "B rubric",
        vec![CriterionInput {
            title: "Q".into(),
            max_score: 5,
            weight: 1.0,
        }],
    )
    .await
    .unwrap();
    let btask = svc::admin::create_task(p, cb, "B task", "", "all", "", 1.0, None, "any")
        .await
        .unwrap();
    let binv = svc::admin::create_invite(p, cb, "participant", None, 5)
        .await
        .unwrap();
    let binv_id: (i64,) = sqlx::query_as("select id from invites where code = $1")
        .bind(&binv)
        .fetch_one(p)
        .await
        .unwrap();
    let bgate = svc::admin::save_milestone(p, cb, None, "B gate", &[bm1], &[])
        .await
        .unwrap();

    // cross-org: every new editing endpoint answers NotFound
    let nf = AppError::NotFound;
    assert_eq!(
        svc::admin::update_program(p, ca, b.program, "x", "incubation", "", "", false)
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::rename_track(p, ca, btrack.0, "x")
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::delete_track(p, ca, btrack.0).await.unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::move_track(p, ca, btrack.0, true)
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(svc::admin::delete_module(p, ca, bm2).await.unwrap_err(), nf);
    assert_eq!(
        svc::admin::move_module(p, ca, bm1, btrack.0, 3, 0)
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::update_item(p, ca, bitem.0, "x", "", None)
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::move_item(p, ca, bitem.0, false)
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::save_quiz_item(p, ca, bm2, None, "Q?", vec!["a".into(), "b".into()], 0)
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::save_rubric(
            p,
            ca,
            Some(brub),
            "x",
            vec![CriterionInput {
                title: "Q".into(),
                max_score: 5,
                weight: 1.0
            }]
        )
        .await
        .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::delete_rubric(p, ca, brub).await.unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::update_task(p, ca, btask, "x", "", "all", "", 1.0, None, "any")
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(svc::admin::delete_task(p, ca, btask).await.unwrap_err(), nf);
    assert_eq!(
        svc::admin::rename_team(p, ca, b.team_a, "x")
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::delete_team(p, ca, b.team_b).await.unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::delete_invite(p, ca, binv_id.0)
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::save_milestone(p, ca, Some(bgate), "x", &[], &[])
            .await
            .unwrap_err(),
        nf
    );
    assert_eq!(
        svc::admin::delete_milestone(p, ca, bgate)
            .await
            .unwrap_err(),
        nf
    );
    // a gate in A cannot reference B's modules
    assert_eq!(
        svc::admin::save_milestone(p, ca, None, "x", &[bm1], &[])
            .await
            .unwrap_err(),
        nf
    );

    // participants and mentors cannot edit
    for who in [&a.p1, &a.mentor] {
        assert!(matches!(
            svc::admin::delete_module(p, who, am1).await.unwrap_err(),
            AppError::Forbidden | AppError::NotFound
        ));
        assert!(matches!(
            svc::admin::update_program(p, who, a.program, "x", "incubation", "", "", true)
                .await
                .unwrap_err(),
            AppError::Forbidden | AppError::NotFound
        ));
        assert!(matches!(
            svc::admin::save_quiz_item(p, who, am2, None, "Q?", vec!["a".into(), "b".into()], 0)
                .await
                .unwrap_err(),
            AppError::Forbidden | AppError::NotFound
        ));
    }

    // own org: edits work, guarded deletes refuse while in use
    let atrack: (i64,) = sqlx::query_as("select track_id from modules where id = $1")
        .bind(am1)
        .fetch_one(p)
        .await
        .unwrap();
    svc::admin::move_module(p, ca, am2, atrack.0, 4, 1)
        .await
        .unwrap();
    let (x, y): (i32, i32) = sqlx::query_as("select pos_x, pos_y from modules where id = $1")
        .bind(am2)
        .fetch_one(p)
        .await
        .unwrap();
    assert_eq!((x, y), (4, 1));
    assert!(
        svc::admin::delete_track(p, ca, atrack.0).await.is_err(),
        "track with modules"
    );
    assert!(
        svc::admin::save_quiz_item(p, ca, am2, None, "Q?", vec!["only".into()], 0)
            .await
            .is_err()
    );
    assert!(
        svc::admin::save_quiz_item(p, ca, am2, None, "Q?", vec!["a".into(), "b".into()], 5)
            .await
            .is_err()
    );
    let q = svc::admin::save_quiz_item(
        p,
        ca,
        am2,
        None,
        "Q3",
        vec!["a".into(), "b".into(), "c".into()],
        1,
    )
    .await
    .unwrap();
    svc::admin::save_quiz_item(
        p,
        ca,
        am2,
        Some(q),
        "Q3 edited",
        vec!["c".into(), "a".into()],
        0,
    )
    .await
    .unwrap();
    svc::admin::move_item(p, ca, q, true).await.unwrap();
    svc::admin::update_program(
        p,
        ca,
        a.program,
        "Renamed",
        "hackathon",
        "2026-10-01",
        "2026-11-01",
        true,
    )
    .await
    .unwrap();
    assert!(svc::admin::update_program(
        p,
        ca,
        a.program,
        "R",
        "hackathon",
        "2026-12-01",
        "2026-11-01",
        true
    )
    .await
    .is_err());

    // notifications: new task, then review result, unread counts and mark read
    let task = svc::admin::create_task(p, ca, "Interview 5 users", "", "all", "", 1.0, None, "any")
        .await
        .unwrap();
    let n1 = svc::notify::list(p, &a.p1).await.unwrap();
    assert!(n1
        .iter()
        .any(|n| n.kind == "task_new" && n.link == format!("/tasks/{task}")));
    assert!(svc::notify::list(p, &b.p1)
        .await
        .unwrap()
        .iter()
        .all(|n| n.kind != "task_new" || !n.subject.contains("Interview")));
    let sub =
        svc::tasks::create_submission(p, &a.p1, task, Some("https://x.org".into()), None, None)
            .await
            .unwrap();
    svc::review::submit_review(p, &a.mentor, sub, vec![], "good".into(), true)
        .await
        .unwrap();
    let n1 = svc::notify::list(p, &a.p1).await.unwrap();
    assert!(n1.iter().any(|n| n.kind == "review_accepted"));
    assert!(svc::notify::unread(p, &a.p1).await.unwrap() >= 2);
    // a user cannot mark someone else's notification
    let other = svc::notify::list(p, &a.p2).await.unwrap();
    if let Some(n) = other.first() {
        svc::notify::mark_read(p, &a.p1, Some(n.id)).await.ok();
        assert!(!svc::notify::list(p, &a.p2).await.unwrap()[0].read);
    }
    svc::notify::mark_read(p, &a.p1, None).await.unwrap();
    assert_eq!(svc::notify::unread(p, &a.p1).await.unwrap(), 0);
    // task with hand-ins cannot be deleted
    assert!(svc::admin::delete_task(p, ca, task).await.is_err());

    // public leaderboard: on for A, off (default) for B
    let slug_a = "fa";
    let pr = svc::public::ranking(p, slug_a, a.program).await.unwrap();
    assert_eq!(pr.people.len(), 3);
    assert!(svc::public::ranking(p, "fb", b.program).await.is_err());
    assert!(svc::public::ranking(p, "fb", a.program).await.is_err());
    let app = server::build_app(state(p));
    let (st, _, body) = http(&app, get(&format!("/o/fa/p/{}/reytinq", a.program), None)).await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        body.contains("Aysel") && !body.contains("fa-p1"),
        "display names only"
    );
    let (st, _, _) = http(&app, get(&format!("/o/fb/p/{}/reytinq", b.program), None)).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // contact requests: stored, honeypot ignored, visible to root only
    svc::public::create_request(
        p,
        "Leyla",
        "Uni",
        "l@example.org",
        "",
        "practicum",
        "hi",
        "az",
        "",
    )
    .await
    .unwrap();
    svc::public::create_request(
        p,
        "Bot",
        "",
        "b@example.org",
        "",
        "other",
        "",
        "en",
        "http://spam",
    )
    .await
    .unwrap();
    assert!(
        svc::public::create_request(p, "", "", "", "", "other", "", "az", "")
            .await
            .is_err()
    );
    let rd = svc::account::root_data(p, &a.root).await.unwrap();
    assert_eq!(rd.requests.len(), 1);
    assert_eq!(rd.stats.orgs, 2);
    assert_eq!(
        svc::account::root_data(p, ca).await.unwrap_err(),
        AppError::Forbidden
    );
    assert_eq!(
        svc::public::set_request_handled(p, ca, rd.requests[0].id, true)
            .await
            .unwrap_err(),
        AppError::Forbidden
    );

    // exports: coordinator gets XLSX (zip), participant does not
    let (_, h, _) = http(
        &app,
        form(
            "/api/login",
            &format!("username=fa-coord&password={PW}"),
            None,
        ),
    )
    .await;
    let cookie = session_cookie(&h);
    let res = app
        .clone()
        .oneshot(get("/export/ranking.xlsx", Some(&cookie)))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(&bytes[..2], b"PK");
    let (st, _, _) = http(&app, get("/export/tasks.xlsx", Some(&cookie))).await;
    assert_eq!(st, StatusCode::OK);
    let (_, h, _) = http(
        &app,
        form("/api/login", &format!("username=fa-p1&password={PW}"), None),
    )
    .await;
    let pcookie = session_cookie(&h);
    let (st, _, _) = http(&app, get("/export/tasks.xlsx", Some(&pcookie))).await;
    assert_ne!(st, StatusCode::OK);
    db.drop().await;
}

#[tokio::test]
async fn release_legacy_redirects_health_root_bootstrap() {
    let db = TestDb::new().await;
    let app = server::build_app(state(&db.pool));
    // old Node app addresses
    for (from, to) in [
        ("/admin", "/demoday/live"),
        ("/admin/pult", "/demoday/pult"),
        ("/admin/qr", "/demoday/qr"),
        ("/admin/setup", "/demoday"),
        ("/admin/programs", "/panel/programs"),
        ("/admin/orgs", "/root"),
        ("/stage/control", "/demoday/pult"),
        ("/team", "/komanda"),
        ("/o/acme/team", "/komanda"),
    ] {
        let (st, h, _) = http(&app, get(from, None)).await;
        assert!(st.is_redirection(), "{from}: {st}");
        assert_eq!(h.get(header::LOCATION).unwrap(), to, "{from}");
    }
    // pages that stay
    let (st, _, _) = http(&app, get("/login", None)).await;
    assert_eq!(st, StatusCode::OK);
    // new coordinator area is guarded
    let (st, h, _) = http(&app, get("/panel", None)).await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    assert_eq!(h.get(header::LOCATION).unwrap(), "/login");
    // health JSON
    for path in ["/api/health", "/healthz"] {
        let (st, h, body) = http(&app, get(path, None)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(h.get(header::CONTENT_TYPE).unwrap(), "application/json");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["db"], "ok");
        assert!(v["version"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(v["migrations"].as_i64().unwrap() >= 4);
    }
    // root bootstrap from a hash: created once, never overwrites
    let h1 = auth::hash_password("first-root-pass").unwrap();
    let h2 = auth::hash_password("second-root-pass").unwrap();
    assert!(auth::hash_is_usable(&h1));
    assert!(!auth::hash_is_usable("plain"));
    assert!(!auth::hash_is_usable("$2b$10$abcdefghijklmnopqrstuv"));
    assert!(svc::account::ensure_root_hash(&db.pool, "boot", "nope")
        .await
        .is_err());
    assert!(svc::account::ensure_root_hash(&db.pool, "boot", &h1)
        .await
        .unwrap());
    assert!(!svc::account::ensure_root_hash(&db.pool, "boot", &h2)
        .await
        .unwrap());
    let (stored,): (String,) =
        sqlx::query_as("select password_hash from users where username = 'boot'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(stored, h1);
    assert!(auth::verify_password("first-root-pass", &stored));
    // an existing non-root user with that name is left alone
    let w = world(&db.pool, "acme").await;
    let _ = w;
    let (name,): (String,) =
        sqlx::query_as("select username from users where role = 'participant' limit 1")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert!(!svc::account::ensure_root_hash(&db.pool, &name, &h2)
        .await
        .unwrap());
    let (root,): (bool,) = sqlx::query_as("select is_root from users where username = $1")
        .bind(&name)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert!(!root);
    db.drop().await;
}
