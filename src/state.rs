use reqwest::Client;

use crate::features::auth::DiscordOAuthClient;

#[derive(Clone)]
pub struct AppState {
    pub http: Client,
    pub oauth: DiscordOAuthClient,
    pub db: toasty::Db,
}
