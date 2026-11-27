//! munsif.im server binary.
//!
//! ```text
//! munsifim                 run the web server (migrations run first)
//! munsifim migrate         only run migrations
//! munsifim seed [--reset]  create the demo organisation (DEMO_PASSWORD)
//! munsifim import-legacy <sqlite.db> [--org-map a=b] [--uploads DIR] [--dry-run]
//! ```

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
    let db = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set")?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&db)
        .await?;
    migrate(&pool).await?;

    if let (Ok(u), Ok(p)) = (
        std::env::var("ROOT_USERNAME"),
        std::env::var("ROOT_PASSWORD"),
    ) {
        if !u.is_empty() && p.len() >= 8 {
            svc::account::ensure_root(&pool, &u, &p)
                .await
                .map_err(|e| format!("root: {e:?}"))?;
        }
    }

    match args.first().map(|s| s.as_str()) {
        Some("migrate") => {
            tracing::info!("migrations done");
            return Ok(());
        }
        Some("seed") => {
            if args.iter().any(|a| a == "--reset") {
                seed::reset(&pool).await?;
                if let (Ok(u), Ok(p)) = (
                    std::env::var("ROOT_USERNAME"),
                    std::env::var("ROOT_PASSWORD"),
                ) {
                    svc::account::ensure_root(&pool, &u, &p)
                        .await
                        .map_err(|e| format!("root: {e:?}"))?;
                }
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
        Some(other) => return Err(format!("unknown command: {other}").into()),
        None => {}
    }

    let data_dir = PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into()));
    std::fs::create_dir_all(&data_dir)?;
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
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
