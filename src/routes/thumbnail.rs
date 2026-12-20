use crate::{
    error::{AppError, ErrorBody, Result},
    middleware::auth_middleware,
    state::AppState,
};
use axum::{
    extract::Query,
    http::{StatusCode, header},
    middleware::{self},
    response::IntoResponse,
};
use serde::Deserialize;
use std::sync::Arc;
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailQuery {
    pub video_url: String,
}

pub fn openapi_router() -> OpenApiRouter<AppState> {
    #[allow(clippy::expect_used)]
    let thumbnail_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(5)
            .burst_size(2)
            .use_headers()
            .key_extractor(SmartIpKeyExtractor)
            .finish()
            .expect("valid thumbnail rate limit configuration"),
    );

    OpenApiRouter::new()
        .routes(routes!(get_thumbnail_handler))
        .route_layer(middleware::from_fn(auth_middleware))
        .route_layer(GovernorLayer::new(thumbnail_rate_limit))
}

#[utoipa::path(
    get,
    path = "/",
    tag = "thumbnail",
    security(("api_key" = [])),
    params(ThumbnailQuery),
    responses(
        (status = 200, description = "compressed webp thumbnail", content_type = "image/webp", body = Vec<u8>),
        (status = 400, description = "missing or invalid videoUrl", body = ErrorBody),
        (status = 401, description = "unauthorized"),
        (status = 429, description = "rate limit exceeded"),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
pub async fn get_thumbnail_handler(
    Query(query): Query<ThumbnailQuery>,
) -> Result<impl IntoResponse, AppError> {
    let video_url = query.video_url.trim();
    if video_url.is_empty() {
        return Err(AppError::BadRequest(
            "videoUrl query parameter is required".into(),
        ));
    }

    let thumbnail_bytes = crate::features::thumbnail::generate_thumbnail(video_url)
        .await
        .map_err(AppError::Internal)?;

    let headers = [
        (header::CONTENT_TYPE, "image/webp"),
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ];

    Ok((StatusCode::OK, headers, thumbnail_bytes))
}
