use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

use crate::db::models::ttcore::Clip;

#[derive(Debug, toasty::Model)]
#[table = "ttcore_videos"]
pub struct Video {
    #[key]
    pub id: String,

    #[unique]
    pub title: String,

    pub submissions_open: bool,
    pub created_at: Timestamp,
    pub message: Option<String>,
    pub message_updated_at: Option<Timestamp>,
    pub hidden: Option<bool>,

    #[has_many]
    pub clips: toasty::Deferred<Vec<Clip>>,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct CreateVideoRequest {
    #[validate(length(
        min = 4,
        max = 48,
        message = "the title has to be longer than 4 characters and shorter than 48 characters"
    ))]
    pub title: String,

    #[validate(length(
        min = 4,
        max = 512,
        message = "the message has to be longer than 4 characters and shorter than 512 characters"
    ))]
    pub message: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct UpdateVideoRequest {
    #[validate(length(
        min = 4,
        max = 48,
        message = "the title has to be longer than 4 characters and shorter than 48 characters"
    ))]
    pub title: Option<String>,

    #[validate(length(
        min = 4,
        max = 512,
        message = "the message has to be longer than 4 characters and shorter than 512 characters"
    ))]
    #[allow(clippy::option_option)]
    pub message: Option<Option<String>>,

    pub submissions_open: Option<bool>,
    #[allow(clippy::option_option)]
    pub hidden: Option<Option<bool>>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct VideoResponse {
    pub id: String,
    pub title: String,
    pub submissions_open: bool,

    #[schema(value_type = String, format = DateTime)]
    pub created_at: Timestamp,

    pub message: Option<String>,

    #[schema(value_type = Option<String>, format = DateTime)]
    pub message_updated_at: Option<Timestamp>,

    pub hidden: Option<bool>,
}

impl From<Video> for VideoResponse {
    fn from(video: Video) -> Self {
        Self {
            id: video.id,
            title: video.title,
            submissions_open: video.submissions_open,
            created_at: video.created_at,
            message: video.message,
            message_updated_at: video.message_updated_at,
            hidden: video.hidden,
        }
    }
}

impl From<&Video> for VideoResponse {
    fn from(video: &Video) -> Self {
        Self {
            id: video.id.clone(),
            title: video.title.clone(),
            submissions_open: video.submissions_open,
            created_at: video.created_at,
            message: video.message.clone(),
            message_updated_at: video.message_updated_at,
            hidden: video.hidden,
        }
    }
}
