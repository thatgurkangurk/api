use crate::{
    db::session_store::ToastySessionStore,
    error::{Context, Result},
    features::auth::{DiscordOAuthClient, build_discord_oauth_client},
};
use std::{env, net::SocketAddr, time::Duration};
use tokio::signal;
use tower_sessions::{
    Expiry, SessionManagerLayer,
    cookie::{SameSite, time::Duration as SessionDuration},
};
use tracing::error;
use tracing_subscriber::EnvFilter;

pub struct Config {
    pub listen_addr: SocketAddr,
    pub database_url: String,
    pub cookie_secure: bool,
    pub http_timeout: Duration,
    pub oauth: DiscordOAuthClient,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let port: u16 = match env::var("PORT") {
            Ok(val) => val.parse().wrap_err("PORT must be a valid u16")?,
            Err(env::VarError::NotPresent) => 3000,
            Err(err) => return Err(err).wrap_err("failed to read PORT environment variable"),
        };

        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgresql://postgres:postgres@localhost:5432/mydb".to_string());

        let oauth = build_discord_oauth_client(
            env::var("DISCORD_CLIENT_ID").wrap_err("DISCORD_CLIENT_ID must be set")?,
            env::var("DISCORD_CLIENT_SECRET").wrap_err("DISCORD_CLIENT_SECRET must be set")?,
            env::var("DISCORD_REDIRECT_URI")
                .unwrap_or_else(|_| "http://localhost:3000/api/auth/discord/callback".to_string()),
        )
        .wrap_err("failed to build Discord OAuth client")?;

        Ok(Self {
            listen_addr: SocketAddr::from(([0, 0, 0, 0], port)),
            database_url,
            cookie_secure: env::var("COOKIE_SECURE").is_ok_and(|v| v == "true"),
            http_timeout: Duration::from_secs(30),
            oauth,
        })
    }
}

pub fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,api=debug")),
        )
        .without_time()
        .init();
}

pub fn build_session_layer(
    store: ToastySessionStore,
    cookie_secure: bool,
) -> SessionManagerLayer<ToastySessionStore> {
    SessionManagerLayer::new(store)
        .with_same_site(SameSite::Lax)
        .with_secure(cookie_secure)
        .with_expiry(Expiry::OnInactivity(SessionDuration::days(7)))
}

pub async fn shutdown_signal() {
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

    tracing::info!("shutdown signal received, draining in-flight requests");
}
