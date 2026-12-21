mod config;
mod db;
mod error;
mod features;
mod middleware;
mod permissions;
mod routes;
mod state;

use config::Config;
use db::Database;
use error::{Context, Result};
use reqwest::Client;
use state::AppState;
use std::env;
use tokio::net::TcpListener;
use tracing::info;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    // return early when `toasty migrate generate` dumps schema via `TOASTY_DUMP_SCHEMA=1`.
    if env::var_os("TOASTY_DUMP_SCHEMA").is_some() {
        return Ok(());
    }

    config::init_tracing();
    let cfg = Config::from_env().wrap_err("failed to load configuration")?;

    let database = Database::connect(&cfg.database_url)
        .await
        .wrap_err("failed to initialize database")?;

    let session_layer = config::build_session_layer(database.session_store, cfg.cookie_secure);
    let http = Client::builder()
        .timeout(cfg.http_timeout)
        .build()
        .wrap_err("failed to build HTTP client")?;

    let app_state = AppState {
        db: database.db,
        http,
        oauth: cfg.oauth,
    };

    let app = routes::router(app_state).layer(session_layer);
    let listener = TcpListener::bind(cfg.listen_addr)
        .await
        .wrap_err_with(|| format!("failed to bind TCP listener on {}", cfg.listen_addr))?;

    info!(addr = %cfg.listen_addr, "listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(config::shutdown_signal())
    .await
    .wrap_err("HTTP server encountered a fatal error")?;

    Ok(())
}
