use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

#[derive(Debug, toasty::Model)]
#[table = "ttcore_profiles"]
pub struct Profile {
    #[key]
    pub id: String,

    #[unique]
    pub name: String,

    pub handle: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct CreateProfileRequest {
    #[validate(length(min = 1, max = 64))]
    pub name: String,

    #[validate(length(min = 1, max = 64))]
    pub handle: Option<String>,

    #[validate(url)]
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProfileResponse {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ListProfilesResponse {
    pub items: Vec<ProfileResponse>,
}

impl From<Profile> for ProfileResponse {
    fn from(profile: Profile) -> Self {
        Self {
            id: profile.id,
            name: profile.name,
            handle: profile.handle,
            avatar_url: profile.avatar_url,
        }
    }
}

impl From<&Profile> for ProfileResponse {
    fn from(profile: &Profile) -> Self {
        Self {
            id: profile.id.clone(),
            name: profile.name.clone(),
            handle: profile.handle.clone(),
            avatar_url: profile.avatar_url.clone(),
        }
    }
}

impl From<Vec<Profile>> for ListProfilesResponse {
    fn from(profiles: Vec<Profile>) -> Self {
        Self {
            items: profiles.into_iter().map(ProfileResponse::from).collect(),
        }
    }
}
