mod health;
mod medal;
mod thumbnail;

use crate::{
    error::{AppError, Result},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::Request,
    http::{HeaderName, HeaderValue},
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use serde::Serialize;
use tower_http::{
    cors::{AllowHeaders, Any, CorsLayer},
    trace::TraceLayer,
};
use ulid::Ulid;
use utoipa::{
    Modify, OpenApi, ToSchema,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_scalar::{Scalar, Servable};

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const X_RATELIMIT_LIMIT: HeaderName = HeaderName::from_static("x-ratelimit-limit");
const X_RATELIMIT_REMAINING: HeaderName = HeaderName::from_static("x-ratelimit-remaining");
const RETRY_AFTER: HeaderName = HeaderName::from_static("retry-after");

#[derive(Clone, Debug)]
struct RequestId(String);

#[derive(Debug, Serialize, ToSchema)]
pub struct HelloResponse {
    pub message: &'static str,
}

struct BearerAddon;

impl Modify for BearerAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer_auth",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .build(),
            ),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "api.gurkz.me"),
    modifiers(&BearerAddon),
    tags(
        (name = "health", description = "health check endpoints"),
        (name = "medal", description = "medal endpoints"),
        (name = "thumbnail", description = "thumbnail endpoints"),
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
        .routes(routes!(hello_world))
        .routes(routes!(health::health))
        .nest("/api/medal", medal::openapi_router())
        .nest("/api/thumbnail", thumbnail::openapi_router())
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
        (status = 200, body = HelloResponse),
        (status = 500, description = "internal server error")
    )
)]
async fn hello_world() -> Result<Json<HelloResponse>, AppError> {
    Ok(Json(HelloResponse {
        message: "Hello, World!",
    }))
}
