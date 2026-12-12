use crate::{
    error::{AppError, Result},
    features::medal::{self, MedalError},
    state::AppState,
};
use axum::{
    Router,
    body::Body,
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
    routing::get,
};
use serde::Deserialize;
use std::{env, sync::Arc};
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};

#[derive(Deserialize)]
pub struct ClipQuery {
    pub url: String,
}

pub fn router() -> Router<AppState> {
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

    Router::new().route(
        "/clip",
        get(clip_download).route_layer(GovernorLayer::new(clip_rate_limit)),
    )
}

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
