mod client;
mod dto;
mod extractor;
mod handlers;

use crate::state::AppState;
use utoipa_axum::{router::OpenApiRouter, routes};

pub use client::{DiscordOAuthClient, build_discord_oauth_client};
pub use extractor::CurrentUser;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::discord_login))
        .routes(routes!(handlers::discord_callback))
        .routes(routes!(handlers::logout))
}
