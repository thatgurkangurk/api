use crate::{
    error::{AppError, Result},
    features::thumbnail::{ffmpeg, image_processing},
    state::AppState,
};
use axum::{
    Router,
    extract::Query,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use bytes::Bytes;
use eyre::Result as EyreResult;
use serde::Deserialize;
use std::sync::Arc;
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailQuery {
    pub video_url: String,
}

pub fn router() -> Router<AppState> {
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

    Router::new().route(
        "/",
        get(get_thumbnail_handler).route_layer(GovernorLayer::new(thumbnail_rate_limit)),
    )
}

pub async fn generate_thumbnail(video_url: &str) -> EyreResult<Bytes> {
    let raw_frame_bytes = ffmpeg::extract_frame(video_url).await?;
    let compressed_webp =
        image_processing::compress_image(&raw_frame_bytes, 320, image::ImageFormat::WebP)?;
    Ok(Bytes::from(compressed_webp))
}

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
