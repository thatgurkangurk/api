use super::dto::{
    CallbackQuery, DiscordUser, SESSION_CSRF_KEY, SESSION_PKCE_KEY, SESSION_USER_ID_KEY,
};
use crate::{
    db::User,
    error::{AppError, Context, ErrorBody, Report},
    state::AppState,
};
use axum::{
    extract::{Query, State},
    http::{HeaderMap, Uri, header::COOKIE},
    response::Redirect,
};
use oauth2::{
    AsyncHttpClient, AuthorizationCode, CsrfToken, HttpRequest, HttpResponse, PkceCodeChallenge,
    PkceCodeVerifier, Scope, TokenResponse,
};
use serde::Deserialize;
use std::{future::Future, pin::Pin};
use thiserror::Error;
use tower_sessions::Session;
use utoipa::IntoParams;

pub(super) mod api_keys;

const SESSION_REDIRECT_TO_KEY: &str = "oauth_redirect_to";
const SESSION_COOKIE_NAME: &str = "id";

#[derive(Debug, Deserialize, IntoParams)]
pub struct LoginQuery {
    pub redirect_to: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct LogoutQuery {
    pub redirect_to: Option<String>,
}

fn allowed_redirect_hosts() -> Vec<String> {
    std::env::var("ALLOWED_REDIRECT_HOSTS")
        .unwrap_or_default()
        .split(',')
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect()
}

fn is_local_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

fn validate_redirect_to(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(target) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    if target.starts_with('/') && !target.starts_with("//") {
        return Ok(Some(target.to_string()));
    }

    let uri: Uri = target
        .parse()
        .map_err(|_| AppError::BadRequest("invalid redirect_to url".to_string()))?;

    let scheme = uri.scheme_str().unwrap_or_default();
    let authority = uri
        .authority()
        .ok_or_else(|| AppError::BadRequest("redirect_to missing host".to_string()))?;

    let authority_lower = authority.as_str().to_ascii_lowercase();
    let host_only = authority.host().to_ascii_lowercase();

    match scheme {
        "https" => {}
        "http" if is_local_host(&host_only) => {}
        _ => {
            return Err(AppError::BadRequest(
                "redirect_to must use https (or http for localhost)".to_string(),
            ));
        }
    }

    let allowed = allowed_redirect_hosts();
    let is_allowed = allowed
        .iter()
        .any(|h| h == &authority_lower || h == &host_only);

    if is_allowed {
        Ok(Some(target.to_string()))
    } else {
        Err(AppError::BadRequest(
            "redirect_to host is not allowed".to_string(),
        ))
    }
}

fn extract_cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some((k, v)) = part.split_once('=')
            && k.trim() == name
        {
            let val = v.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn percent_encode_component(input: &str) -> String {
    use std::fmt::Write;

    let mut out = String::with_capacity(input.len() * 3);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

fn append_session_query(target: &str, session_id: &str) -> String {
    let encoded = percent_encode_component(session_id);
    if let Some((base, fragment)) = target.split_once('#') {
        let sep = if base.contains('?') { '&' } else { '?' };
        format!("{base}{sep}session={encoded}#{fragment}")
    } else {
        let sep = if target.contains('?') { '&' } else { '?' };
        format!("{target}{sep}session={encoded}")
    }
}

#[derive(Debug, Error)]
#[error("{0}")]
struct BridgeError(String);

struct HttpClientBridge(reqwest::Client);

impl<'c> AsyncHttpClient<'c> for HttpClientBridge {
    type Error = BridgeError;
    type Future =
        Pin<Box<dyn Future<Output = std::result::Result<HttpResponse, Self::Error>> + Send + 'c>>;

    fn call(&'c self, request: HttpRequest) -> Self::Future {
        let http = self.0.clone();
        Box::pin(async move {
            let method = request.method().clone();
            let uri = request.uri().to_string();
            let req_headers: Vec<(String, Vec<u8>)> = request
                .headers()
                .iter()
                .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes().to_vec()))
                .collect();
            let body = request.into_body();

            let mut builder = http.request(method, uri).body(body);
            for (name, raw_val) in req_headers {
                if let Ok(val) = reqwest::header::HeaderValue::from_bytes(&raw_val) {
                    builder = builder.header(name, val);
                }
            }

            let resp = builder
                .send()
                .await
                .map_err(|e| BridgeError(format!("oauth http request failed: {e}")))?;

            let status_code = resp.status().as_u16();
            let resp_headers: Vec<(String, Vec<u8>)> = resp
                .headers()
                .iter()
                .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes().to_vec()))
                .collect();
            let bytes = resp
                .bytes()
                .await
                .map_err(|e| BridgeError(format!("failed reading oauth response body: {e}")))?
                .to_vec();

            let mut out = oauth2::http::Response::builder().status(status_code);
            if let Some(out_headers) = out.headers_mut() {
                for (name, raw_val) in resp_headers {
                    if let (Ok(h_name), Ok(h_val)) = (
                        oauth2::http::HeaderName::from_bytes(name.as_bytes()),
                        oauth2::http::HeaderValue::from_bytes(&raw_val),
                    ) {
                        out_headers.append(h_name, h_val);
                    }
                }
            }

            out.body(bytes)
                .map_err(|e| BridgeError(format!("failed building oauth response: {e}")))
        })
    }
}

async fn exchange_discord_code(
    state: AppState,
    code: String,
    verifier_secret: String,
) -> std::result::Result<String, AppError> {
    let bridge = HttpClientBridge(state.http.clone());

    let token_res = state
        .oauth
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(PkceCodeVerifier::new(verifier_secret))
        .request_async(&bridge)
        .await
        .map_err(|e| {
            AppError::Internal(Report::msg(format!("discord token exchange failed: {e}")))
        })?;

    Ok(token_res.access_token().secret().clone())
}

async fn upsert_discord_user(
    db: &mut toasty::Db,
    discord_user: DiscordUser,
) -> std::result::Result<User, AppError> {
    if let Ok(mut existing) = User::get_by_discord_id(db, &discord_user.id).await {
        let username = discord_user.username;
        let name = discord_user.global_name;
        let avatar = discord_user.avatar;
        let email = discord_user.email;
        let email_verified = discord_user.verified;

        toasty::update!(existing {
            username: username.clone(),
            name: name.clone(),
            avatar: avatar.clone(),
            email: email.clone(),
            email_verified,
        })
        .exec(db)
        .await
        .map_err(Report::from)
        .context("failed to update existing discord user")?;

        existing.username = username;
        existing.name = name;
        existing.avatar = avatar;
        existing.email = email;
        existing.email_verified = email_verified;
        return Ok(existing);
    }

    let created = toasty::create!(User {
        id: ulid::Ulid::generate().to_string(),
        discord_id: discord_user.id,
        username: discord_user.username,
        name: discord_user.global_name,
        avatar: discord_user.avatar,
        email: discord_user.email,
        email_verified: discord_user.verified,
    })
    .exec(db)
    .await
    .map_err(Report::from)
    .context("failed to create discord user")?;
    Ok(created)
}

#[derive(IntoParams)]
#[allow(dead_code)]
struct CallbackQueryParams {
    code: String,
    state: String,
}

#[utoipa::path(
    get,
    path = "/discord",
    tag = "auth",
    params(LoginQuery),
    responses(
        (status = 307, description = "redirect to discord oauth authorization"),
        (status = 400, description = "invalid redirect_to", body = ErrorBody),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
pub async fn discord_login(
    State(state): State<AppState>,
    session: Session,
    Query(query): Query<LoginQuery>,
) -> std::result::Result<Redirect, AppError> {
    let redirect_to = validate_redirect_to(query.redirect_to.as_deref())?;

    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

    let (auth_url, csrf_token) = state
        .oauth
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("identify".to_string()))
        .add_scope(Scope::new("email".to_string()))
        .set_pkce_challenge(pkce_challenge)
        .url();

    session
        .insert(SESSION_CSRF_KEY, csrf_token.secret().clone())
        .await
        .map_err(Report::from)
        .context("failed to store OAuth CSRF token in session")?;

    session
        .insert(SESSION_PKCE_KEY, pkce_verifier.secret().clone())
        .await
        .map_err(Report::from)
        .context("failed to store OAuth PKCE verifier in session")?;

    if let Some(target) = redirect_to {
        session
            .insert(SESSION_REDIRECT_TO_KEY, target)
            .await
            .map_err(Report::from)
            .context("failed to store OAuth redirect_to in session")?;
    } else {
        let _ = session.remove::<String>(SESSION_REDIRECT_TO_KEY).await;
    }

    session
        .save()
        .await
        .map_err(Report::from)
        .context("failed to persist OAuth session before redirect")?;

    Ok(Redirect::temporary(auth_url.as_str()))
}

#[utoipa::path(
    get,
    path = "/discord/callback",
    tag = "auth",
    params(CallbackQueryParams),
    responses(
        (status = 303, description = "redirect to app after discord login"),
        (status = 400, description = "invalid or missing oauth state/verifier", body = ErrorBody),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
pub async fn discord_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    session: Session,
    Query(query): Query<CallbackQuery>,
) -> std::result::Result<Redirect, AppError> {
    let expected_state: String = session
        .remove(SESSION_CSRF_KEY)
        .await
        .map_err(Report::from)
        .context("failed to read OAuth CSRF token from session")?
        .ok_or_else(|| AppError::BadRequest("missing oauth state".to_string()))?;

    let verifier_secret: String = session
        .remove(SESSION_PKCE_KEY)
        .await
        .map_err(Report::from)
        .context("failed to read OAuth PKCE verifier from session")?
        .ok_or_else(|| AppError::BadRequest("missing pkce verifier".to_string()))?;

    let redirect_to: Option<String> = session
        .remove(SESSION_REDIRECT_TO_KEY)
        .await
        .map_err(Report::from)
        .context("failed to read OAuth redirect_to from session")?;

    if query.state != expected_state {
        return Err(AppError::BadRequest("invalid oauth state".to_string()));
    }

    let access_token = exchange_discord_code(state.clone(), query.code, verifier_secret).await?;

    let discord_user = state
        .http
        .get("https://discord.com/api/users/@me")
        .bearer_auth(access_token)
        .send()
        .await
        .context("failed to call discord /users/@me")?
        .error_for_status()
        .context("discord /users/@me returned error status")?
        .json::<DiscordUser>()
        .await
        .context("failed to decode discord user payload")?;

    let mut db = state.db.clone();
    let user = upsert_discord_user(&mut db, discord_user).await?;

    session
        .cycle_id()
        .await
        .map_err(Report::from)
        .context("failed to cycle session ID after login")?;

    session
        .insert(SESSION_USER_ID_KEY, user.id)
        .await
        .map_err(Report::from)
        .context("failed to store authenticated user_id in session")?;

    session
        .save()
        .await
        .map_err(Report::from)
        .context("failed to persist authenticated session")?;

    let mut target =
        validate_redirect_to(redirect_to.as_deref())?.unwrap_or_else(|| "/".to_string());

    let is_external_target = target.starts_with("http://") || target.starts_with("https://");
    if is_external_target
        && let Some(session_id) = session
            .id()
            .map(|id| id.to_string())
            .or_else(|| extract_cookie_value(&headers, SESSION_COOKIE_NAME))
    {
        target = append_session_query(&target, &session_id);
    }

    Ok(Redirect::to(&target))
}

#[utoipa::path(
    post,
    path = "/logout",
    tag = "auth",
    params(LogoutQuery),
    responses(
        (status = 303, description = "redirect to app after logout"),
        (status = 400, description = "invalid redirect_to", body = ErrorBody),
        (status = 500, description = "internal server error", body = ErrorBody),
    )
)]
pub async fn logout(
    session: Session,
    Query(query): Query<LogoutQuery>,
) -> std::result::Result<Redirect, AppError> {
    let target =
        validate_redirect_to(query.redirect_to.as_deref())?.unwrap_or_else(|| "/".to_string());

    session
        .flush()
        .await
        .map_err(Report::from)
        .context("failed to flush session on logout")?;

    Ok(Redirect::to(&target))
}
