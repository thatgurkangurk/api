use crate::{
    error::{AppError, ErrorBody, Result},
    features::thumbnail::{ffmpeg, image_processing},
    state::AppState,
};
use axum::{
    extract::{Query, Request},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use bytes::Bytes;
use eyre::Result as EyreResult;
use serde::Deserialize;
use std::{env, sync::Arc};
use subtle::ConstantTimeEq;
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

fn constant_time_eq(a: &str, b: &str) -> bool {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    a_bytes.len() == b_bytes.len() && bool::from(a_bytes.ct_eq(b_bytes))
}

async fn auth_middleware(
    headers: HeaderMap,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    if let Ok(expected_token) = env::var("TOKEN") {
        if expected_token.is_empty() {
            return Err(StatusCode::UNAUTHORIZED);
        }

        let auth_header = headers
            .get(header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok());

        let token = auth_header
            .and_then(|auth| auth.strip_prefix("Bearer "))
            .map(str::trim)
            .ok_or(StatusCode::UNAUTHORIZED)?;

        if !constant_time_eq(token, &expected_token) {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }

    Ok(next.run(req).await)
}

pub async fn generate_thumbnail(video_url: &str) -> EyreResult<Bytes> {
    let raw_frame_bytes = ffmpeg::extract_frame(video_url).await?;
    let compressed_webp =
        image_processing::compress_image(&raw_frame_bytes, 320, image::ImageFormat::WebP)?;
    Ok(Bytes::from(compressed_webp))
}

#[utoipa::path(
    get,
    path = "/",
    tag = "thumbnail",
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

    let thumbnail_bytes = generate_thumbnail(video_url)
        .await
        .map_err(AppError::Internal)?;

    let headers = [
        (header::CONTENT_TYPE, "image/webp"),
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ];

    Ok((StatusCode::OK, headers, thumbnail_bytes))
}
