use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::{error, info, warn};

#[derive(Debug, Error)]
pub enum MedalError {
    #[error("failed to reach medal service: {0}")]
    Transport(#[from] reqwest::Error),

    #[error("medal service rejected request with status {0}")]
    UpstreamStatus(reqwest::StatusCode),

    #[error("medal response missing valid source url")]
    MissingSource,
}

#[derive(Serialize)]
struct ClipPayload<'a> {
    url: &'a str,
}

#[derive(Deserialize)]
struct ClipResponse {
    src: Option<String>,
}

pub async fn fetch_clip_source(
    http: &Client,
    base_url: &str,
    url: &str,
) -> Result<String, MedalError> {
    let base = base_url.trim_end_matches('/');
    let target_url = format!("{base}/api/clip");

    let res = http
        .post(&target_url)
        .json(&ClipPayload { url })
        .send()
        .await
        .map_err(|err| {
            error!(%err, %target_url, "failed to send clip request");
            MedalError::Transport(err)
        })?;

    if !res.status().is_success() {
        let status = res.status();
        warn!(%status, reason = ?status.canonical_reason(), "clip service returned non-success");
        return Err(MedalError::UpstreamStatus(status));
    }

    let body: ClipResponse = res.json().await.map_err(|err| {
        error!(%err, "failed to decode clip response json");
        MedalError::Transport(err)
    })?;

    let Some(src) = body.src.filter(|s| !s.is_empty()) else {
        info!("clip response had no valid src");
        return Err(MedalError::MissingSource);
    };

    Ok(src)
}

pub async fn download_clip(
    http: &Client,
    base_url: &str,
    url: &str,
) -> Result<Response, MedalError> {
    let src = fetch_clip_source(http, base_url, url).await?;

    let res = http.get(&src).send().await.map_err(|err| {
        error!(%err, %src, "failed to download video stream");
        MedalError::Transport(err)
    })?;

    if !res.status().is_success() {
        let status = res.status();
        warn!(%status, %src, reason = ?status.canonical_reason(), "video host returned non-success");
        return Err(MedalError::UpstreamStatus(status));
    }

    Ok(res)
}
