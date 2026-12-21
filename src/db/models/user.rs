use serde::Serialize;

use crate::db::models::ApiKey;

#[derive(Debug, toasty::Model)]
pub struct User {
    #[key]
    pub id: String,

    #[unique]
    pub discord_id: String,

    pub username: String,
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub email: Option<String>,
    pub email_verified: bool,

    #[default(false)]
    pub admin: bool,

    #[has_many]
    pub api_keys: toasty::Deferred<Vec<ApiKey>>,
}

impl User {
    pub fn avatar_url(&self) -> String {
        self.avatar.as_deref().map_or_else(
            || {
                let index = self
                    .discord_id
                    .parse::<u64>()
                    .map_or(0, |id| (id >> 22) % 6);
                format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
            },
            |hash| {
                let ext = if hash.starts_with("a_") { "gif" } else { "png" };
                format!(
                    "https://cdn.discordapp.com/avatars/{}/{}.{}",
                    self.discord_id, hash, ext
                )
            },
        )
    }
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct UserResponse {
    pub id: String,
    pub discord_id: String,
    pub username: String,
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub avatar_url: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub admin: bool,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        let avatar_url = user.avatar_url();
        Self {
            id: user.id,
            discord_id: user.discord_id,
            username: user.username,
            name: user.name,
            avatar: user.avatar,
            avatar_url,
            email: user.email,
            email_verified: user.email_verified,
            admin: user.admin,
        }
    }
}

impl From<&User> for UserResponse {
    fn from(user: &User) -> Self {
        Self {
            id: user.id.clone(),
            discord_id: user.discord_id.clone(),
            username: user.username.clone(),
            name: user.name.clone(),
            avatar: user.avatar.clone(),
            avatar_url: user.avatar_url(),
            email: user.email.clone(),
            email_verified: user.email_verified,
            admin: user.admin,
        }
    }
}
