//! munsif.im server binary.
//!
//! ```text
//! munsifim                 run the web server (migrations run first)
//! munsifim migrate         only run migrations
//! munsifim seed [--reset]  create the demo organisation (DEMO_PASSWORD)
//! munsifim import-legacy <sqlite.db> [--org-map a=b] [--uploads DIR] [--dry-run] [--counts-only]
//! munsifim set-password <username>   (NEW_PASSWORD in env)
//! munsifim hash-password             (NEW_PASSWORD in env; prints an argon2id hash for ROOT_PASSWORD_HASH)
//! munsifim audit-passwords           (counts of usable / unusable password hashes)
//! munsifim healthcheck               (GET /api/health on LEPTOS_SITE_ADDR; for the Docker HEALTHCHECK)
//! ```
//!
//! Start-up (server mode): migrations (PRE_MIGRATE_CMD backup first), root
//! bootstrap (ROOT_USERNAME + ROOT_PASSWORD_HASH or ROOT_PASSWORD, never
//! overwrites an existing user), optional LEGACY_IMPORT_PATH import.

use app::ssr::{svc, AppState};
use server::{build_app, leptos_options, migrate, seed};
use sqlx::postgres::PgPoolOptions;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // commands that do not need the database
    match args.first().map(|s| s.as_str()) {
        Some("healthcheck") => return healthcheck().await,
        Some("hash-password") => {
            let pw = std::env::var("NEW_PASSWORD").map_err(|_| "NEW_PASSWORD is not set")?;
            if pw.chars().count() < 8 {
                return Err("NEW_PASSWORD: at least 8 characters".into());
            }
            let hash = app::ssr::auth::hash_password(&pw).map_err(|e| format!("hash: {e:?}"))?;
            println!("{hash}");
            return Ok(());
        }
        _ => {}
    }
    let db = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set")?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&db)
        .await?;
    migrate(&pool).await?;
    bootstrap_root(&pool).await;

    match args.first().map(|s| s.as_str()) {
        Some("migrate") => {
            tracing::info!("migrations done");
            return Ok(());
        }
        Some("seed") => {
            if args.iter().any(|a| a == "--reset") {
                seed::reset(&pool).await?;
                bootstrap_root(&pool).await;
            }
            let pw = std::env::var("DEMO_PASSWORD").map_err(|_| "DEMO_PASSWORD is not set")?;
            seed::seed(&pool, &pw).await?;
            return Ok(());
        }
        // F2 DemoDay (branch f2-demoday): import the old Node app's SQLite data
        Some("import-legacy") => {
            server::demoday::legacy::cli(&pool, &args[1..]).await?;
            return Ok(());
        }
        // F2 DemoDay (branch f2-demoday): new password for an imported coordinator
        // whose old hash could not be kept (password from NEW_PASSWORD, not argv)
        Some("set-password") => {
            let user = args
                .get(1)
                .ok_or("usage: munsifim set-password <username> (NEW_PASSWORD in env)")?;
            let pw = std::env::var("NEW_PASSWORD").map_err(|_| "NEW_PASSWORD is not set")?;
            if pw.chars().count() < 8 {
                return Err("NEW_PASSWORD: at least 8 characters".into());
            }
            let hash = app::ssr::auth::hash_password(&pw).map_err(|e| format!("hash: {e:?}"))?;
            let r = sqlx::query("update users set password_hash = $2 where username = $1")
                .bind(user)
                .bind(hash)
                .execute(&pool)
                .await?;
            if r.rows_affected() == 0 {
                return Err(format!("no user {user}").into());
            }
            sqlx::query(
                "delete from sessions where user_id = (select id from users where username = $1)",
            )
            .bind(user)
            .execute(&pool)
            .await?;
            println!("password set for {user}");
            return Ok(());
        }
        // counts only: how many accounts can sign in with their stored hash
        Some("audit-passwords") => {
            let rows: Vec<(String, String)> =
                sqlx::query_as("select role, password_hash from users order by role")
                    .fetch_all(&pool)
                    .await?;
            let mut by_role: std::collections::BTreeMap<String, (usize, usize)> =
                Default::default();
            for (role, h) in &rows {
                let e = by_role.entry(role.clone()).or_default();
                if app::ssr::auth::hash_is_usable(h) {
                    e.0 += 1;
                } else {
                    e.1 += 1;
                }
            }
            for (role, (ok, bad)) in by_role {
                println!("{role}: usable {ok}, unusable {bad}");
            }
            return Ok(());
        }
        Some(other) => return Err(format!("unknown command: {other}").into()),
        None => {}
    }

    let data_dir = PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into()));
    std::fs::create_dir_all(&data_dir)?;
    if let Some(st) = server::demoday::legacy::run_at_start(&pool, &data_dir).await {
        server::set_start_status("legacy_import", st);
    }
    let leptos_options = leptos_options();
    let addr = leptos_options.site_addr;
    let state = AppState {
        leptos_options,
        pool,
        data_dir,
    };
    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("listening on http://{addr}");
    axum::serve(listener, app.into_make_service())
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

/// Ctrl-C or SIGTERM (docker stop) ends the server gracefully.
async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
}

/// Root account from env, only when no user with that name exists.
/// `ROOT_PASSWORD_HASH` (argon2 PHC, production) wins over `ROOT_PASSWORD` (local).
async fn bootstrap_root(pool: &sqlx::PgPool) {
    let Some(user) = std::env::var("ROOT_USERNAME")
        .ok()
        .filter(|u| !u.trim().is_empty())
    else {
        return;
    };
    let hash = match std::env::var("ROOT_PASSWORD_HASH")
        .ok()
        .filter(|h| !h.trim().is_empty())
    {
        Some(h) => h.trim().to_string(),
        None => match std::env::var("ROOT_PASSWORD") {
            Ok(p) if p.chars().count() >= 8 => match app::ssr::auth::hash_password(&p) {
                Ok(h) => h,
                Err(e) => {
                    tracing::error!("root bootstrap: hash failed: {e:?}");
                    return;
                }
            },
            _ => return,
        },
    };
    let status = match svc::account::ensure_root_hash(pool, &user, &hash).await {
        Ok(true) => {
            tracing::info!("root bootstrap: account {user} created");
            "created"
        }
        Ok(false) => "exists",
        Err(e) => {
            tracing::error!("root bootstrap failed: {e:?}");
            "failed"
        }
    };
    server::set_start_status("root_bootstrap", serde_json::json!(status));
}

/// Docker HEALTHCHECK: GET /api/health on the local port, exit code 0 on HTTP 200.
async fn healthcheck() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let addr = std::env::var("LEPTOS_SITE_ADDR").unwrap_or_else(|_| "127.0.0.1:3200".into());
    let port = addr.rsplit(':').next().unwrap_or("3000").to_string();
    let fut = async {
        let mut s = tokio::net::TcpStream::connect(format!("127.0.0.1:{port}")).await?;
        s.write_all(b"GET /api/health HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).await?;
        Ok::<_, std::io::Error>(String::from_utf8_lossy(&buf).to_string())
    };
    let res = tokio::time::timeout(std::time::Duration::from_secs(4), fut)
        .await
        .map_err(|_| "health: timeout")??;
    let status_line = res.lines().next().unwrap_or("");
    if status_line.split_whitespace().nth(1) == Some("200") {
        Ok(())
    } else {
        Err(format!("health: {status_line}").into())
    }
}
