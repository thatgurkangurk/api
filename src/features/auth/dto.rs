use serde::Deserialize;

pub const SESSION_CSRF_KEY: &str = "oauth.csrf_token";
pub const SESSION_PKCE_KEY: &str = "oauth.pkce_verifier";
pub const SESSION_USER_ID_KEY: &str = "auth.user_id";

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    pub code: String,
    pub state: String,
}

#[derive(Debug, Deserialize)]
pub struct DiscordUser {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub email: Option<String>,
    #[serde(default)]
    pub verified: bool,
}
