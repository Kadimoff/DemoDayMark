//! Shared helpers for the DemoDay integration tests (throwaway databases,
//! HTTP calls against the router, a real TCP server for WebSocket tests).
#![allow(dead_code)]

use app::ssr::auth::{self, AuthCtx};
use app::ssr::{svc, AppState};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use tower::ServiceExt;

pub const PW: &str = "test-password-1";

pub struct TestDb {
    pub pool: PgPool,
    pub name: String,
    pub admin_url: String,
    pub url: String,
}

impl TestDb {
    pub async fn new() -> TestDb {
        Self::with_conns(10).await
    }
    pub async fn with_conns(n: u32) -> TestDb {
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
            .max_connections(n)
            .connect(&url)
            .await
            .unwrap();
        server::migrate(&pool).await.unwrap();
        TestDb {
            pool,
            name,
            admin_url: base,
            url,
        }
    }

    pub async fn drop(self) {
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

pub fn state(pool: &PgPool) -> AppState {
    AppState {
        leptos_options: server::leptos_options(),
        pool: pool.clone(),
        data_dir: std::env::temp_dir().join(format!("munsifim-dd-test-{}", std::process::id())),
    }
}

pub struct Org {
    pub slug: String,
    /// `msid=<token>` of the coordinator
    pub coord: String,
    pub ctx: AuthCtx,
    pub program: i64,
}

/// An org with a coordinator and one active programme.
pub async fn org(pool: &PgPool, slug: &str) -> Org {
    svc::account::ensure_root(pool, "root", PW).await.unwrap();
    let (rt, _) = svc::account::login(pool, "root", PW).await.unwrap();
    let root = auth::resolve(pool, &rt).await.unwrap().unwrap();
    svc::account::root_create_org(
        pool,
        &root,
        &format!("Org {slug}"),
        slug,
        "Koordinator",
        &format!("{slug}-coord"),
        PW,
    )
    .await
    .unwrap();
    let (tok, _) = svc::account::login(pool, &format!("{slug}-coord"), PW)
        .await
        .unwrap();
    let ctx = auth::resolve(pool, &tok).await.unwrap().unwrap();
    let program = svc::admin::create_program(
        pool,
        &ctx,
        "Payız 2026",
        "incubation",
        "2026-09-01",
        "2026-12-31",
    )
    .await
    .unwrap();
    let ctx = auth::resolve(pool, &tok).await.unwrap().unwrap();
    assert_eq!(ctx.program_id, Some(program));
    Org {
        slug: slug.to_string(),
        coord: format!("msid={tok}"),
        ctx,
        program,
    }
}

pub struct Res {
    pub status: StatusCode,
    pub headers: axum::http::HeaderMap,
    pub body: String,
}

impl Res {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
    /// `name=value` of a Set-Cookie header
    pub fn cookie(&self, name: &str) -> Option<String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with(&format!("{name}=")))
            .map(|v| v.split(';').next().unwrap_or("").to_string())
    }
}

pub async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: &str,
    body: Option<Value>,
) -> Res {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, "127.0.0.1:3220");
    if !cookie.is_empty() {
        b = b.header(header::COOKIE, cookie);
    }
    let req = match body {
        Some(v) => b
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    Res {
        status,
        headers,
        body: String::from_utf8_lossy(&bytes).to_string(),
    }
}

pub async fn get(app: &axum::Router, uri: &str, cookie: &str) -> Res {
    call(app, "GET", uri, cookie, None).await
}

pub async fn post(app: &axum::Router, uri: &str, cookie: &str, body: Value) -> Res {
    call(app, "POST", uri, cookie, Some(body)).await
}

/// Enables DemoDay with `teams` teams (entry scores 40, 41, ...) and `jurors`
/// jurors that redeem their QR; returns (team ids, juror cookies).
pub async fn demoday(
    app: &axum::Router,
    o: &Org,
    teams: usize,
    jurors: usize,
) -> (Vec<i64>, Vec<String>) {
    let r = post(
        app,
        "/dd/api/admin/enable",
        &o.coord,
        serde_json::json!({"name": format!("{} DemoDay", o.slug)}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let mut ids = Vec::new();
    for i in 0..teams {
        let r = post(
            app,
            "/dd/api/admin/teams/save",
            &o.coord,
            serde_json::json!({"name": format!("{} Komanda {}", o.slug, i + 1), "project": format!("Layihə {}", i + 1), "entry_score": 40.0 + i as f64}),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        ids.push(r.json()["id"].as_i64().unwrap());
    }
    let mut cookies = Vec::new();
    for i in 0..jurors {
        let r = post(
            app,
            "/dd/api/admin/jurors/add",
            &o.coord,
            serde_json::json!({}),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        let link = r.json()["link"].as_str().unwrap().to_string();
        let code = link.rsplit('/').next().unwrap().to_string();
        let r = post(
            app,
            "/dd/api/j/redeem",
            "",
            serde_json::json!({"code": code, "name": format!("Münsif {} {}", o.slug, i + 1)}),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        cookies.push(r.cookie("mjj").unwrap());
    }
    (ids, cookies)
}

/// Full marks scaled: every criterion gets `v` clamped to its max.
pub fn values(state: &Value, v: i64) -> Value {
    let mut m = serde_json::Map::new();
    for c in state["criteria"].as_array().unwrap() {
        let max = c["max_score"].as_i64().unwrap();
        m.insert(
            c["key"].as_str().unwrap().to_string(),
            Value::from(v.min(max)),
        );
    }
    Value::Object(m)
}

/// Starts the app on a random local port (for WebSocket tests).
pub async fn serve(app: axum::Router) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service())
            .await
            .unwrap();
    });
    addr
}

pub type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

pub async fn ws_connect(addr: std::net::SocketAddr, query: &str, cookie: &str) -> Ws {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut req = format!("ws://{addr}/dd/ws?{query}")
        .into_client_request()
        .unwrap();
    if !cookie.is_empty() {
        req.headers_mut().insert("cookie", cookie.parse().unwrap());
    }
    let (ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    ws
}

/// Next text message (JSON), or None after `ms` milliseconds.
pub async fn next_msg(ws: &mut Ws, ms: u64) -> Option<Value> {
    use futures_util::StreamExt;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(ms);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(left, ws.next()).await {
            Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(t)))) => {
                return serde_json::from_str(t.as_str()).ok()
            }
            Ok(Some(Ok(_))) => continue,
            _ => return None,
        }
    }
}

/// Waits for a message of type `t`; returns it (other messages are skipped).
pub async fn wait_for(ws: &mut Ws, t: &str, ms: u64) -> Option<Value> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(ms);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return None;
        }
        match next_msg(ws, left.as_millis() as u64).await {
            Some(m) if m["t"] == t => return Some(m),
            Some(_) => continue,
            None => return None,
        }
    }
}
