use super::dto::SESSION_USER_ID_KEY;
use crate::{
    db::User,
    error::{AppError, Context, Report},
    state::AppState,
};
use axum::{
    extract::{FromRef, FromRequestParts, OptionalFromRequestParts},
    http::request::Parts,
};
use tower_sessions::Session;

#[derive(Debug, Clone)]
pub struct AuthUserId(pub String);

impl<S> FromRequestParts<S> for AuthUserId
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Self::Rejection> {
        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|(status, msg)| AppError::BadRequest(format!("{status}: {msg}")))?;

        let user_id: String = session
            .get(SESSION_USER_ID_KEY)
            .await
            .map_err(Report::from)
            .context("failed to read authenticated user_id from session")?
            .ok_or_else(|| AppError::Unauthorised("not logged in".to_string()))?;

        Ok(Self(user_id))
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
        let AuthUserId(user_id) = AuthUserId::from_request_parts(parts, state).await?;

        let app_state = AppState::from_ref(state);
        let mut db = app_state.db.clone();

        let user = User::get_by_id(&mut db, user_id)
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
        let AuthUserId(user_id) = match AuthUserId::from_request_parts(parts, state).await {
            Ok(id) => id,
            Err(AppError::Unauthorised(_)) => return Ok(None),
            Err(err) => return Err(err),
        };

        let app_state = AppState::from_ref(state);
        let mut db = app_state.db.clone();

        let user = User::get_by_id(&mut db, user_id)
            .await
            .map_err(|_| AppError::NotFound("user not found".to_string()))?;

        Ok(Some(Self(user)))
    }
}
