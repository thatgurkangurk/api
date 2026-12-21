use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use jiff::Timestamp;
use validator::Validate;

use crate::db::models::ttcore::clip::{
    Clip, ClipResponse, ListClipsResponse, SubmitClipRequest, UpdateClipRequest,
};
use crate::db::models::ttcore::video::Video;
use crate::features::auth::Require;
use crate::permissions::perms;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/videos/{video_id}/clips",
    params(("video_id" = String, Path, description = "target video id")),
    request_body = SubmitClipRequest,
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 201, description = "submit clip", body = ClipResponse),
        (status = 400, description = "invalid request"),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden or submissions closed"),
        (status = 404, description = "video not found")
    ),
    tag = "ttcore/clips"
)]
pub async fn submit_clip(
    State(state): State<AppState>,
    user: Require<perms::TtcoreSubmit>,
    Path(video_id): Path<String>,
    Json(req): Json<SubmitClipRequest>,
) -> Result<(StatusCode, Json<ClipResponse>), (StatusCode, String)> {
    req.validate()
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let mut db = state.db.clone();

    let video = Video::get_by_id(&mut db, &video_id)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "video not found".to_string()))?;

    if !video.submissions_open {
        return Err((
            StatusCode::FORBIDDEN,
            "submissions are closed for this video".to_string(),
        ));
    }

    let clip = Clip::create()
        .id(ulid::Ulid::generate().to_string())
        .created_by_id(user.id.clone())
        .video_id(video_id)
        .url(req.url.trim().to_string())
        .title(req.title.trim().to_string())
        .selected(false)
        .created_at(Timestamp::now())
        .overridden_profile_data_id(None)
        .songs(req.songs.unwrap_or_default())
        .thumbnail(req.thumbnail)
        .note(req.note.map(|n| n.trim().to_string()))
        .exec(&mut db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok((StatusCode::CREATED, Json(ClipResponse::from(clip))))
}

#[utoipa::path(
    get,
    path = "/videos/{video_id}/clips",
    params(("video_id" = String, Path, description = "target video id")),
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 200, description = "list clips for video", body = ListClipsResponse),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden")
    ),
    tag = "ttcore/clips"
)]
pub async fn list_clips(
    State(state): State<AppState>,
    _user: Require<perms::TtcoreManage>,
    Path(video_id): Path<String>,
) -> Result<Json<ListClipsResponse>, (StatusCode, String)> {
    let mut db = state.db.clone();
    let clips = Clip::filter_by_video_id(&video_id)
        .exec(&mut db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(ListClipsResponse::from(clips)))
}

#[utoipa::path(
    get,
    path = "/videos/{video_id}/clips/{clip_id}",
    params(
        ("video_id" = String, Path, description = "target video id"),
        ("clip_id" = String, Path, description = "clip id")
    ),
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 200, description = "get clip by id", body = ClipResponse),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden"),
        (status = 404, description = "clip not found")
    ),
    tag = "ttcore/clips"
)]
pub async fn get_clip(
    State(state): State<AppState>,
    _user: Require<perms::TtcoreManage>,
    Path((video_id, clip_id)): Path<(String, String)>,
) -> Result<Json<ClipResponse>, (StatusCode, String)> {
    let mut db = state.db.clone();
    let clip = Clip::get_by_id(&mut db, &clip_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if clip.video_id != video_id {
        return Err((StatusCode::NOT_FOUND, "clip not found".to_string()));
    }

    Ok(Json(ClipResponse::from(clip)))
}

#[utoipa::path(
    patch,
    path = "/videos/{video_id}/clips/{clip_id}",
    params(
        ("video_id" = String, Path, description = "target video id"),
        ("clip_id" = String, Path, description = "clip id")
    ),
    request_body = UpdateClipRequest,
    security(
        ("bearer_auth" = []),
        ("cookie_auth" = []),
    ),
    responses(
        (status = 200, description = "update clip", body = ClipResponse),
        (status = 400, description = "invalid request"),
        (status = 401, description = "unauthorised"),
        (status = 403, description = "forbidden"),
        (status = 404, description = "clip not found")
    ),
    tag = "ttcore/clips"
)]
pub async fn update_clip(
    State(state): State<AppState>,
    _user: Require<perms::TtcoreManage>,
    Path((video_id, clip_id)): Path<(String, String)>,
    Json(req): Json<UpdateClipRequest>,
) -> Result<Json<ClipResponse>, (StatusCode, String)> {
    req.validate()
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let mut db = state.db.clone();
    let mut clip = Clip::get_by_id(&mut db, &clip_id)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "clip not found".to_string()))?;

    if clip.video_id != video_id {
        return Err((StatusCode::NOT_FOUND, "clip not found".to_string()));
    }

    let mut update = clip.update();

    if let Some(url) = req.url {
        update = update.url(url.trim().to_string());
    }

    if let Some(title) = req.title {
        update = update.title(title.trim().to_string());
    }

    if let Some(selected) = req.selected {
        update = update.selected(selected);
    }

    if let Some(overridden_profile_data_id) = req.overridden_profile_data_id {
        update = update.overridden_profile_data_id(overridden_profile_data_id);
    }

    if let Some(songs) = req.songs {
        update = update.songs(songs);
    }

    if let Some(thumbnail) = req.thumbnail {
        update = update.thumbnail(thumbnail);
    }

    if let Some(note) = req.note {
        update = update.note(note.map(|n| n.trim().to_string()));
    }

    update
        .exec(&mut db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(ClipResponse::from(clip)))
}
