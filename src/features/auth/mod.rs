mod client;
mod dto;
mod extractor;
mod handlers;

use crate::state::AppState;
use utoipa_axum::{router::OpenApiRouter, routes};

pub use client::{DiscordOAuthClient, build_discord_oauth_client};
pub use extractor::{CurrentUser, Require};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::discord_login))
        .routes(routes!(handlers::discord_callback))
        .routes(routes!(handlers::logout))
        .routes(routes!(handlers::api_keys::list_api_keys))
        .routes(routes!(handlers::api_keys::create_api_key))
        .routes(routes!(handlers::api_keys::delete_api_key))
        .routes(routes!(handlers::api_keys::create_service_api_key))
}
