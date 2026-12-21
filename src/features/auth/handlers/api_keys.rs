use crate::{
    db::models::api_key::{ApiKey, ApiKeyResponse, CreateApiKeyRequest},
    error::{AppError, Context, ErrorBody, Report},
    features::auth::extractor::CurrentUser,
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

#[utoipa::path(
    get,
    path = "/api-keys",
    tag = "api-keys",
    responses(
        (status = 200, description = "list current user's api keys", body = Vec<ApiKeyResponse>),
        (status = 401, description = "unauthorized", body = ErrorBody),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
pub async fn list_api_keys(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> std::result::Result<Json<Vec<ApiKeyResponse>>, AppError> {
    let mut db = state.db.clone();

    let keys = ApiKey::filter_by_user_id(&user.id)
        .exec(&mut db)
        .await
        .map_err(Report::from)
        .context("failed to list api keys")?;

    let out = keys.into_iter().map(ApiKeyResponse::from).collect();
    Ok(Json(out))
}

#[utoipa::path(
    post,
    path = "/api-keys",
    tag = "api-keys",
    request_body = CreateApiKeyRequest,
    responses(
        (status = 201, description = "create api key", body = ApiKeyResponse),
        (status = 400, description = "invalid request", body = ErrorBody),
        (status = 401, description = "unauthorized", body = ErrorBody),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
pub async fn create_api_key(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(req): Json<CreateApiKeyRequest>,
) -> std::result::Result<(StatusCode, Json<ApiKeyResponse>), AppError> {
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::BadRequest("api key name is required".to_string()));
    }

    let mut db = state.db.clone();
    let created = toasty::create!(ApiKey {
        id: ulid::Ulid::generate().to_string(),
        user_id: user.id,
        name,
        created_at: time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default(),
    })
    .exec(&mut db)
    .await
    .map_err(Report::from)
    .context("failed to create api key")?;

    Ok((StatusCode::CREATED, Json(ApiKeyResponse::from(created))))
}

#[utoipa::path(
    delete,
    path = "/api-keys/{id}",
    tag = "api-keys",
    params(
        ("id" = String, Path, description = "ULID api key id")
    ),
    responses(
        (status = 204, description = "deleted api key"),
        (status = 401, description = "unauthorized", body = ErrorBody),
        (status = 404, description = "api key not found", body = ErrorBody),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
pub async fn delete_api_key(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<String>,
) -> std::result::Result<StatusCode, AppError> {
    let mut db = state.db.clone();

    let key = ApiKey::get_by_id(&mut db, &id)
        .await
        .map_err(|_| AppError::NotFound("api key not found".to_string()))?;

    if key.user_id != user.id && !user.admin {
        return Err(AppError::NotFound("api key not found".to_string()));
    }

    key.delete()
        .exec(&mut db)
        .await
        .map_err(Report::from)
        .context("failed to delete api key")?;

    Ok(StatusCode::NO_CONTENT)
}
