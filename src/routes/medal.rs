use crate::{
    error::{AppError, ErrorBody, Result},
    features::medal::{self, MedalError},
    state::AppState,
};
use axum::{
    body::Body,
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use serde::Deserialize;
use std::{env, sync::Arc};
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Deserialize, IntoParams)]
pub struct ClipQuery {
    pub url: String,
}

pub fn openapi_router() -> OpenApiRouter<AppState> {
    #[allow(clippy::expect_used)]
    let clip_rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(5)
            .burst_size(2)
            .use_headers()
            .key_extractor(SmartIpKeyExtractor)
            .finish()
            .expect("valid clip rate limit configuration"),
    );

    OpenApiRouter::new()
        .routes(routes!(clip_download))
        .route_layer(GovernorLayer::new(clip_rate_limit))
}

#[utoipa::path(
    get,
    path = "/clip",
    tag = "medal",
    params(ClipQuery),
    responses(
        (status = 200, description = "clip video stream", content_type = "video/mp4", body = Vec<u8>),
        (status = 400, description = "invalid or missing clip url", body = ErrorBody),
        (status = 429, description = "rate limit exceeded"),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
async fn clip_download(
    State(state): State<AppState>,
    Query(query): Query<ClipQuery>,
) -> Result<Response, AppError> {
    let url = query.url.trim();
    if url.is_empty() {
        return Err(AppError::BadRequest(
            "url query parameter is required".into(),
        ));
    }

    let medal_url = env::var("MEDAL_URL").map_err(|err| AppError::Internal(err.into()))?;

    let upstream = medal::download_clip(&state.http, &medal_url, url)
        .await
        .map_err(|err| match err {
            MedalError::UpstreamStatus(_) | MedalError::MissingSource => {
                AppError::BadRequest(err.to_string())
            }
            MedalError::Transport(e) => AppError::Internal(e.into()),
        })?;

    let content_type = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .cloned()
        .unwrap_or_else(|| HeaderValue::from_static("video/mp4"));

    let content_length = upstream.headers().get(header::CONTENT_LENGTH).cloned();
    let stream = Body::from_stream(upstream.bytes_stream());

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type);

    if let Some(len) = content_length {
        builder = builder.header(header::CONTENT_LENGTH, len);
    }

    let response = builder
        .body(stream)
        .map_err(|err| AppError::Internal(err.into()))?;

    Ok(response)
}
