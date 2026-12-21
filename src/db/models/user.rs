use serde::Serialize;

use crate::{db::models::ApiKey, permissions::Permission};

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

    pub permissions: Vec<String>,
}

impl User {
    pub fn has(&self, perm: Permission) -> bool {
        let target = perm.as_str();
        self.permissions.iter().any(|p| p == target)
    }

    pub fn has_any(&self, perms: &[Permission]) -> bool {
        perms.iter().copied().any(|p| self.has(p))
    }

    pub fn grant(&mut self, perm: Permission) {
        let s = perm.as_str();
        if !self.permissions.iter().any(|p| p == s) {
            self.permissions.push(s.to_owned());
        }
    }

    pub fn revoke(&mut self, perm: Permission) {
        let s = perm.as_str();
        self.permissions.retain(|p| p != s);
    }

    pub fn parsed_permissions(&self) -> Vec<Permission> {
        let mut seen = std::collections::HashSet::with_capacity(self.permissions.len());
        self.permissions
            .iter()
            .filter_map(|p| p.parse::<Permission>().ok())
            .filter(|perm| seen.insert(*perm))
            .collect()
    }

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
    pub permissions: Vec<Permission>,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        let avatar_url = user.avatar_url();
        let permissions = user.parsed_permissions();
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
            permissions,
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
            permissions: user.parsed_permissions(),
        }
    }
}
