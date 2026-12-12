mod health;

use crate::error::{AppError, Result};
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

#[derive(Clone, Debug)]
struct RequestId(String);

#[derive(Debug, Serialize)]
pub struct HelloResponse {
    pub message: &'static str,
}

pub fn router() -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(AllowHeaders::mirror_request())
        .expose_headers([X_REQUEST_ID]);

    let trace = TraceLayer::new_for_http().make_span_with(|req: &Request| {
        let req_id = req
            .extensions()
            .get::<RequestId>()
            .map(|id| id.0.as_str())
            .unwrap_or("unknown");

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

async fn hello_world() -> Result<Json<HelloResponse>, AppError> {
    Ok(Json(HelloResponse {
        message: "Hello, World!",
    }))
}
