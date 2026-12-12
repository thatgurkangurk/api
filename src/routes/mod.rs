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

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
const X_RATELIMIT_LIMIT: HeaderName = HeaderName::from_static("x-ratelimit-limit");
const X_RATELIMIT_REMAINING: HeaderName = HeaderName::from_static("x-ratelimit-remaining");
const RETRY_AFTER: HeaderName = HeaderName::from_static("retry-after");

#[derive(Clone, Debug)]
struct RequestId(String);

#[derive(Debug, Serialize)]
pub struct HelloResponse {
    pub message: &'static str,
}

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

    Router::new()
        .route("/", get(hello_world))
        .route("/health", get(health::health))
        .nest("/api/medal", medal::router())
        .nest("/api/thumbnail", thumbnail::router())
        .layer(trace)
        .layer(middleware::from_fn(attach_request_id))
        .layer(cors)
        .with_state(state)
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

async fn hello_world() -> Result<Json<HelloResponse>, AppError> {
    Ok(Json(HelloResponse {
        message: "Hello, World!",
    }))
}
