mod routes;

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::state::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(routes::video::list_videos))
        .routes(routes!(routes::video::get_video))
        .routes(routes!(routes::video::create_video))
        .routes(routes!(routes::video::update_video))
        .routes(routes!(routes::clip::submit_clip))
        .routes(routes!(routes::clip::list_clips))
        .routes(routes!(routes::clip::get_clip))
        .routes(routes!(routes::clip::update_clip))
        .routes(routes!(routes::profile::create_profile))
        .routes(routes!(routes::profile::list_profiles))
}
