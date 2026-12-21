use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

use crate::db::User;
use crate::db::models::ttcore::Profile;
use crate::db::models::ttcore::Video;

#[derive(Debug, toasty::Model)]
#[table = "ttcore_clips"]
pub struct Clip {
    #[key]
    pub id: String,

    #[index]
    pub created_by_id: String,

    #[belongs_to(key = created_by_id, references = id)]
    pub creator: toasty::Deferred<User>,

    #[index]
    pub video_id: String,

    #[belongs_to(key = video_id, references = id)]
    pub video: toasty::Deferred<Video>,

    #[unique]
    pub url: String,

    pub title: String,
    pub selected: bool,
    pub created_at: Timestamp,

    #[index]
    pub overridden_profile_data_id: Option<String>,

    #[belongs_to(key = overridden_profile_data_id, references = id)]
    pub overridden_profile_data: toasty::Deferred<Option<Profile>>,

    pub songs: Vec<String>,
    pub thumbnail: Option<Vec<u8>>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct SubmitClipRequest {
    #[validate(url(message = "must be a valid URL"))]
    pub url: String,

    #[validate(length(
        min = 1,
        max = 128,
        message = "title must be between 1 and 128 characters"
    ))]
    pub title: String,

    #[validate(length(
        min = 1,
        max = 512,
        message = "note must be between 1 and 512 characters"
    ))]
    pub note: Option<String>,

    pub songs: Option<Vec<String>>,
    pub thumbnail: Option<Vec<u8>>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct CreateClipRequest {
    pub created_by_id: String,
    pub video_id: String,

    #[validate(url(message = "must be a valid URL"))]
    pub url: String,

    #[validate(length(min = 1, max = 128))]
    pub title: String,

    pub selected: Option<bool>,
    pub overridden_profile_data_id: Option<String>,
    pub songs: Option<Vec<String>>,
    pub thumbnail: Option<Vec<u8>>,

    #[validate(length(min = 1, max = 512))]
    pub note: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, ToSchema)]
pub struct ClipResponse {
    pub id: String,
    pub created_by_id: String,
    pub video_id: String,
    pub url: String,
    pub title: String,
    pub selected: bool,

    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,

    pub overridden_profile_data_id: Option<String>,
    pub songs: Vec<String>,
    pub thumbnail: Option<Vec<u8>>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct UpdateClipRequest {
    #[validate(url(message = "must be a valid URL"))]
    pub url: Option<String>,

    #[validate(length(
        min = 1,
        max = 128,
        message = "title must be between 1 and 128 characters"
    ))]
    pub title: Option<String>,

    pub selected: Option<bool>,
    #[allow(clippy::option_option)]
    pub overridden_profile_data_id: Option<Option<String>>,
    pub songs: Option<Vec<String>>,
    #[allow(clippy::option_option)]
    pub thumbnail: Option<Option<Vec<u8>>>,

    #[validate(length(
        min = 1,
        max = 512,
        message = "note must be between 1 and 512 characters"
    ))]
    pub note: Option<Option<String>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ListClipsResponse {
    pub items: Vec<ClipResponse>,
}

impl From<Clip> for ClipResponse {
    fn from(clip: Clip) -> Self {
        Self {
            id: clip.id,
            created_by_id: clip.created_by_id,
            video_id: clip.video_id,
            url: clip.url,
            title: clip.title,
            selected: clip.selected,
            created_at: clip.created_at,
            overridden_profile_data_id: clip.overridden_profile_data_id,
            songs: clip.songs,
            thumbnail: clip.thumbnail,
            note: clip.note,
        }
    }
}

impl From<&Clip> for ClipResponse {
    fn from(clip: &Clip) -> Self {
        Self {
            id: clip.id.clone(),
            created_by_id: clip.created_by_id.clone(),
            video_id: clip.video_id.clone(),
            url: clip.url.clone(),
            title: clip.title.clone(),
            selected: clip.selected,
            created_at: clip.created_at,
            overridden_profile_data_id: clip.overridden_profile_data_id.clone(),
            songs: clip.songs.clone(),
            thumbnail: clip.thumbnail.clone(),
            note: clip.note.clone(),
        }
    }
}

impl From<Vec<Clip>> for ListClipsResponse {
    fn from(clips: Vec<Clip>) -> Self {
        Self {
            items: clips.into_iter().map(ClipResponse::from).collect(),
        }
    }
}
