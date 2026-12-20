mod error;
mod features;
mod middleware;
mod routes;
mod state;

use error::{Context, Result};
use reqwest::Client;
use state::AppState;
use std::{env, net::SocketAddr, time::Duration};
use tokio::{net::TcpListener, signal};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,api=debug")),
        )
        .without_time()
        .init();

    let addr = listen_addr().wrap_err("failed to resolve listen address")?;
    let http = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .wrap_err("failed to build HTTP client")?;

    let app = routes::router(AppState { http });

    let listener = TcpListener::bind(addr)
        .await
        .wrap_err_with(|| format!("failed to bind TCP listener on {addr}"))?;

    info!(%addr, "listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .wrap_err("HTTP server encountered a fatal error")?;

    Ok(())
}

fn listen_addr() -> Result<SocketAddr> {
    let port: u16 = match env::var("PORT") {
        Ok(val) => val.parse().wrap_err("PORT must be a valid u16")?,
        Err(env::VarError::NotPresent) => 3000,
        Err(err) => return Err(err).wrap_err("failed to read PORT environment variable"),
    };

    Ok(SocketAddr::from(([0, 0, 0, 0], port)))
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = signal::ctrl_c().await {
            error!(%err, "failed to listen for Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(err) => {
                error!(%err, "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }

    info!("shutdown signal received, draining in-flight requests");
}
