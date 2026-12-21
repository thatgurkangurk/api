use super::dto::SESSION_USER_ID_KEY;
use crate::{
    db::{User, models::api_key::ApiKey},
    error::{AppError, Context, Report},
    state::AppState,
};
use axum::{
    extract::{FromRef, FromRequestParts, OptionalFromRequestParts},
    http::{HeaderMap, header::AUTHORIZATION, request::Parts},
};
use tower_sessions::Session;

fn extract_api_key(headers: &HeaderMap) -> Option<String> {
    headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            headers
                .get("x-api-key")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        })
}

#[derive(Debug, Clone)]
pub enum AuthSource {
    Session,
    #[allow(dead_code)]
    ApiKey(String),
}

#[derive(Debug, Clone)]
pub struct AuthUserId {
    pub user_id: String,
    #[allow(dead_code)]
    pub source: AuthSource,
}

impl<S> FromRequestParts<S> for AuthUserId
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Self::Rejection> {
        if let Some(key_id) = extract_api_key(&parts.headers) {
            let app_state = AppState::from_ref(state);
            let mut db = app_state.db.clone();

            let key = ApiKey::get_by_id(&mut db, &key_id)
                .await
                .map_err(|_| AppError::Unauthorised("invalid api key".to_string()))?;

            return Ok(Self {
                user_id: key.user_id,
                source: AuthSource::ApiKey(key.id),
            });
        }

        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|(status, msg)| AppError::BadRequest(format!("{status}: {msg}")))?;

        let user_id: String = session
            .get(SESSION_USER_ID_KEY)
            .await
            .map_err(Report::from)
            .context("failed to read authenticated user_id from session")?
            .ok_or_else(|| AppError::Unauthorised("not logged in".to_string()))?;

        Ok(Self {
            user_id,
            source: AuthSource::Session,
        })
    }
}

#[derive(Debug)]
pub struct CurrentUser(pub User);

impl<S> FromRequestParts<S> for CurrentUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Self::Rejection> {
        let auth = AuthUserId::from_request_parts(parts, state).await?;

        let app_state = AppState::from_ref(state);
        let mut db = app_state.db.clone();

        let user = User::get_by_id(&mut db, auth.user_id)
            .await
            .map_err(|_| AppError::NotFound("user not found".to_string()))?;

        Ok(Self(user))
    }
}

impl<S> OptionalFromRequestParts<S> for CurrentUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Option<Self>, Self::Rejection> {
        let auth = match AuthUserId::from_request_parts(parts, state).await {
            Ok(auth) => auth,
            Err(AppError::Unauthorised(_)) => return Ok(None),
            Err(err) => return Err(err),
        };

        let app_state = AppState::from_ref(state);
        let mut db = app_state.db.clone();

        let user = User::get_by_id(&mut db, auth.user_id)
            .await
            .map_err(|_| AppError::NotFound("user not found".to_string()))?;

        Ok(Some(Self(user)))
    }
}
