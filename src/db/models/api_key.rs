use serde::{Deserialize, Serialize};

use crate::db::User;

#[derive(Debug, toasty::Model)]
pub struct ApiKey {
    #[key]
    pub id: String,

    #[index]
    pub user_id: String,

    #[belongs_to(key = user_id, references = id)]
    pub user: toasty::Deferred<User>,

    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreateApiKeyRequest {
    pub name: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ApiKeyResponse {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub created_at: String,
}

impl From<ApiKey> for ApiKeyResponse {
    fn from(key: ApiKey) -> Self {
        Self {
            id: key.id,
            user_id: key.user_id,
            name: key.name,
            created_at: key.created_at,
        }
    }
}

impl From<&ApiKey> for ApiKeyResponse {
    fn from(key: &ApiKey) -> Self {
        Self {
            id: key.id.clone(),
            user_id: key.user_id.clone(),
            name: key.name.clone(),
            created_at: key.created_at.clone(),
        }
    }
}
