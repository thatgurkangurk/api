use crate::features::auth::Require;
use crate::permissions::perms::{self, TtcoreManage};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use jiff::Timestamp;
use serde::Serialize;
use utoipa::ToSchema;
use validator::Validate;

use crate::db::models::ttcore::video::{
    CreateVideoRequest, UpdateVideoRequest, Video, VideoResponse,
};
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
pub struct ListVideosResponse {
    pub items: Vec<VideoResponse>,
}

#[utoipa::path(
    post,
    path = "/videos",
    request_body = CreateVideoRequest,
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 201, description = "create video", body = VideoResponse),
        (status = 400, description = "invalid request"),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden")
    ),
    tag = "ttcore/videos"
)]
pub async fn create_video(
    State(state): State<AppState>,
    _user: Require<TtcoreManage>,
    Json(req): Json<CreateVideoRequest>,
) -> Result<(StatusCode, Json<VideoResponse>), (StatusCode, String)> {
    req.validate()
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let title = req.title.trim().to_string();
    let message = req.message.map(|m| m.trim().to_string());
    let now = Timestamp::now();
    let message_updated_at = message.as_ref().map(|_| now);

    let video = Video::create()
        .id(ulid::Ulid::generate().to_string())
        .title(title)
        .submissions_open(true)
        .created_at(now)
        .message(message)
        .message_updated_at(message_updated_at)
        .hidden(None)
        .exec(&mut state.db.clone())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok((StatusCode::CREATED, Json(VideoResponse::from(video))))
}

#[utoipa::path(
    get,
    path = "/videos",
    responses(
        (status = 200, description = "list all videos", body = ListVideosResponse),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden")
    ),
    tag = "ttcore/videos"
)]
pub async fn list_videos(
    State(state): State<AppState>,
    _user: Require<perms::TtcoreSubmit>,
) -> Result<Json<ListVideosResponse>, (StatusCode, String)> {
    let mut db = state.db.clone();
    let videos: Vec<Video> = Video::all()
        .exec(&mut db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let items = videos.into_iter().map(VideoResponse::from).collect();

    Ok(Json(ListVideosResponse { items }))
}

#[utoipa::path(
    get,
    path = "/videos/{id}",
    params(("id" = String, Path, description = "video id")),
    responses(
        (status = 200, description = "get video by id", body = VideoResponse),
        (status = 404, description = "video not found")
    ),
    tag = "ttcore/videos"
)]
pub async fn get_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<VideoResponse>, (StatusCode, String)> {
    let mut db = state.db.clone();
    let video = Video::get_by_id(&mut db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(VideoResponse::from(video)))
}

#[utoipa::path(
    patch,
    path = "/videos/{id}",
    params(("id" = String, Path, description = "video id")),
    request_body = UpdateVideoRequest,
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 200, description = "update video", body = VideoResponse),
        (status = 400, description = "invalid request"),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden"),
        (status = 404, description = "video not found")
    ),
    tag = "ttcore/videos"
)]
pub async fn update_video(
    State(state): State<AppState>,
    _user: Require<TtcoreManage>,
    Path(id): Path<String>,
    Json(req): Json<UpdateVideoRequest>,
) -> Result<Json<VideoResponse>, (StatusCode, String)> {
    req.validate()
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let mut db = state.db.clone();
    let mut video = Video::get_by_id(&mut db, &id)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "video not found".to_string()))?;

    let mut update = video.update();

    if let Some(title) = req.title {
        update = update.title(title.trim().to_string());
    }

    if let Some(message) = req.message {
        let now = Timestamp::now();
        match message {
            Some(m) => {
                update = update
                    .message(Some(m.trim().to_string()))
                    .message_updated_at(Some(now));
            }
            None => {
                update = update.message(None).message_updated_at(None);
            }
        }
    }

    if let Some(submissions_open) = req.submissions_open {
        update = update.submissions_open(submissions_open);
    }

    if let Some(hidden) = req.hidden {
        update = update.hidden(hidden);
    }

    update
        .exec(&mut db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(VideoResponse::from(video)))
}
