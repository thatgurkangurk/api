use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use validator::Validate;

use crate::db::models::ttcore::profile::{
    CreateProfileRequest, ListProfilesResponse, Profile, ProfileResponse,
};
use crate::features::auth::Require;
use crate::permissions::perms::TtcoreManage;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/profiles",
    request_body = CreateProfileRequest,
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 201, description = "create profile", body = ProfileResponse),
        (status = 400, description = "invalid request"),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden")
    ),
    tag = "ttcore/profiles"
)]
pub async fn create_profile(
    State(state): State<AppState>,
    _user: Require<TtcoreManage>,
    Json(req): Json<CreateProfileRequest>,
) -> Result<(StatusCode, Json<ProfileResponse>), (StatusCode, String)> {
    req.validate()
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let mut db = state.db.clone();
    let profile = Profile::create()
        .id(ulid::Ulid::generate().to_string())
        .name(req.name.trim().to_string())
        .handle(req.handle.map(|h| h.trim().to_string()))
        .avatar_url(req.avatar_url.map(|u| u.trim().to_string()))
        .exec(&mut db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok((StatusCode::CREATED, Json(ProfileResponse::from(profile))))
}

#[utoipa::path(
    get,
    path = "/profiles",
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 200, description = "list profiles", body = ListProfilesResponse),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden")
    ),
    tag = "ttcore/profiles"
)]
pub async fn list_profiles(
    State(state): State<AppState>,
    _user: Require<TtcoreManage>,
) -> Result<Json<ListProfilesResponse>, (StatusCode, String)> {
    let mut db = state.db.clone();
    let profiles: Vec<Profile> = Profile::all()
        .exec(&mut db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(ListProfilesResponse::from(profiles)))
}
