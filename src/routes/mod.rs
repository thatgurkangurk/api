mod health;
mod medal;
mod thumbnail;

use crate::{
    db::models::{
        api_key::{ApiKey, ApiKeyResponse},
        user::UserResponse,
    },
    error::{AppError, Context, Report, Result},
    features::{self, auth::CurrentUser},
    state::AppState,
};
use askama::Template;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderName, HeaderValue},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
use tower_http::{
    cors::{AllowHeaders, Any, CorsLayer},
    trace::TraceLayer,
};
use ulid::Ulid;
use utoipa::{
    Modify, OpenApi,
    openapi::security::{
        ApiKey as OpenApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme,
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_scalar::{Scalar, Servable};

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const X_RATELIMIT_LIMIT: HeaderName = HeaderName::from_static("x-ratelimit-limit");
const X_RATELIMIT_REMAINING: HeaderName = HeaderName::from_static("x-ratelimit-remaining");
const RETRY_AFTER: HeaderName = HeaderName::from_static("retry-after");

#[derive(Clone, Debug)]
struct RequestId(String);

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    user: Option<UserResponse>,
}

#[derive(Template)]
#[template(path = "me/api_keys.html")]
struct ApiKeysPageTemplate {
    user: UserResponse,
    keys: Vec<ApiKeyResponse>,
}

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer_auth",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("ULID")
                    .build(),
            ),
        );
        components.add_security_scheme(
            "cookie_auth",
            SecurityScheme::ApiKey(OpenApiKey::Cookie(ApiKeyValue::new("id"))),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "api.gurkz.me"),
    modifiers(&SecurityAddon),
    tags(
        (name = "health", description = "health check endpoints"),
        (name = "medal", description = "medal endpoints"),
        (name = "thumbnail", description = "thumbnail endpoints"),
        (name = "api-keys", description = "api key management"),
    )
)]
struct ApiDoc;

pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(AllowHeaders::mirror_request())
        .expose_headers([
            X_REQUEST_ID,
            X_RATELIMIT_LIMIT,
            X_RATELIMIT_REMAINING,
            RETRY_AFTER,
        ]);

    let trace = TraceLayer::new_for_http().make_span_with(|req: &Request| {
        let req_id = req
            .extensions()
            .get::<RequestId>()
            .map_or("unknown", |id| id.0.as_str());

        tracing::info_span!(
            "http_request",
            req_id,
            method = %req.method(),
            uri = %req.uri(),
        )
    });

    let (router, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(index))
        .routes(routes!(me))
        .routes(routes!(api_keys_page))
        .routes(routes!(health::health))
        .nest("/api/auth", features::auth::router())
        .nest("/api/medal", medal::openapi_router())
        .nest("/api/thumbnail", thumbnail::openapi_router())
        .nest("/api/ttcore", features::ttcore::router())
        .with_state(state)
        .split_for_parts();

    router
        .route(
            "/scalar/openapi.json",
            get({
                let api = api.clone();
                move || async move { Json(api) }
            }),
        )
        .merge(Scalar::with_url("/scalar", api))
        .layer(trace)
        .layer(middleware::from_fn(attach_request_id))
        .layer(cors)
}

async fn attach_request_id(mut req: Request, next: Next) -> Response {
    let id = Ulid::generate().to_string();
    req.extensions_mut().insert(RequestId(id.clone()));

    let mut res = next.run(req).await;
    if let Ok(value) = HeaderValue::from_str(&id) {
        res.headers_mut().insert(X_REQUEST_ID, value);
    }
    res
}

#[utoipa::path(
    get,
    path = "/",
    responses(
        (status = 200, content_type = "text/html", body = String),
        (status = 500, description = "internal server error", body = crate::error::ErrorBody),
    )
)]
async fn index(user: Option<CurrentUser>) -> Result<impl IntoResponse, AppError> {
    let user = user.map(|CurrentUser(u)| UserResponse::from(u));

    let html = IndexTemplate { user }
        .render()
        .map_err(Report::from)
        .context("failed to render index template")?;

    Ok(Html(html))
}

#[utoipa::path(
    get,
    path = "/me",
    security(("cookie_auth" = [])),
    responses(
        (status = 200, description = "current authenticated user", body = UserResponse),
        (status = 401, description = "unauthorized", body = crate::error::ErrorBody),
        (status = 500, description = "internal server error", body = crate::error::ErrorBody),
    )
)]
async fn me(CurrentUser(user): CurrentUser) -> Json<UserResponse> {
    Json(UserResponse::from(user))
}

#[utoipa::path(
    get,
    path = "/me/api-keys",
    tag = "api-keys",
    security(("cookie_auth" = [])),
    responses(
        (status = 200, content_type = "text/html", body = String),
        (status = 307, description = "redirect to discord oauth login"),
        (status = 500, description = "internal server error", body = crate::error::ErrorBody),
    )
)]
async fn api_keys_page(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
) -> Result<Response, AppError> {
    let Some(CurrentUser(user)) = user else {
        return Ok(Redirect::temporary("/api/auth/discord").into_response());
    };

    let mut db = state.db.clone();

    let keys = ApiKey::filter_by_user_id(&user.id)
        .exec(&mut db)
        .await
        .map_err(Report::from)
        .context("failed to load api keys")?;

    let html = ApiKeysPageTemplate {
        user: UserResponse::from(&user),
        keys: keys.into_iter().map(ApiKeyResponse::from).collect(),
    }
    .render()
    .map_err(Report::from)
    .context("failed to render api keys page")?;

    Ok(Html(html).into_response())
}
