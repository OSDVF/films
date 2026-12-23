//! Password hashing, admin seeding, JWT/cookie issuance and authentication.
//!
//! Passwords are never stored or logged: the `users` table only holds an
//! Argon2id PHC string (salted, one-way). The single admin account is seeded
//! from `DEFAULT_ADMIN_LOGIN`/`DEFAULT_ADMIN_PASSWORD` at startup when it does
//! not exist yet; there is deliberately no user management API.
//!
//! Clients authenticate with either HTTP Basic (CLI, Swagger UI), a Bearer
//! JWT (`Authorization: Bearer <token>`), or the same JWT in an HttpOnly
//! session cookie (browsers, set by `POST /auth/login`).

use std::{net::IpAddr, sync::Arc, time::Duration};

use argon2::{
    Algorithm as Argon2Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier,
    Version,
    password_hash::{Error as PasswordHashError, try_generate_salt},
};
use axum::{
    extract::{Request, State},
    http::{
        HeaderValue,
        header::{AUTHORIZATION, COOKIE},
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Utc;
use cookie::{Cookie, SameSite};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, Set};
use serde::{Deserialize, Serialize};
use tracing::Instrument;

use crate::{
    consts::{MAX_LOGIN_LEN, MAX_PASSWORD_LEN},
    entity::users::{self, Entity as Users},
    error::AppError,
    ratelimit::{RateLimiter, client_ip, retry_after_secs},
};

/// Issuer claim, validated on every token.
const ISSUER: &str = "films";
/// Name of the session cookie carrying the JWT.
const SESSION_COOKIE: &str = "films_session";

/// Shared application state: database plus authentication configuration.
#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    /// Throttles failed attempts per client address; each attempt costs an
    /// Argon2 verification, which must not be driveable at will.
    pub failures: Arc<RateLimiter>,
    /// Hash verified for unknown logins so that a missing user costs the same
    /// as a wrong password.
    pub dummy_hash: Arc<str>,
    pub jwt: Arc<JwtConfig>,
    /// Whether HTTP Basic credentials are accepted (`ENABLE_BASIC_AUTH`).
    pub enable_basic_auth: bool,
    /// Widest accepted statistics range (`MAX_STATISTICS_MONTHS`).
    pub max_statistics_months: i64,
    /// Highest accepted rating (`MAX_RATING`).
    pub max_rating: i32,
}

#[derive(Clone)]
pub struct JwtConfig {
    /// HMAC secret; at least 32 bytes (enforced by the config).
    pub secret: Arc<[u8]>,
    pub ttl: Duration,
    /// `Secure` attribute of the session cookie; keep it on unless serving
    /// plain HTTP in development.
    pub cookie_secure: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    iss: String,
    iat: i64,
    exp: i64,
}

// --- passwords ---------------------------------------------------------------

// Argon2id cost parameters. Memory is the strongest lever against parallel
// cracking hardware, but every concurrent verification holds `m_cost` while it
// runs, so raise it only as far as the deployment can spare. These values take
// ~120 ms on the development machine; re-measure on the target hardware with
// `cargo test --release argon2_timing -- --ignored --nocapture` and keep the
// result in the 0.1-0.5 s range. Stored hashes embed their own parameters, so
// changing these only affects hashes created afterwards.
const ARGON2_M_COST: u32 = 64 * 1024; // KiB, i.e. 64 MiB
const ARGON2_T_COST: u32 = 4;
const ARGON2_P_COST: u32 = 1;

fn argon2() -> Argon2<'static> {
    let params = Params::new(ARGON2_M_COST, ARGON2_T_COST, ARGON2_P_COST, None)
        .expect("the ARGON2_* constants form a valid parameter set");
    Argon2::new(Argon2Algorithm::Argon2id, Version::V0x13, params)
}

/// Hash a password with Argon2id and a fresh random salt.
pub fn hash_password(password: &str) -> Result<String, PasswordHashError> {
    let salt = try_generate_salt().map_err(|_| PasswordHashError::RngFailure)?;
    Ok(argon2()
        .hash_password_with_salt(password.as_bytes(), &salt)?
        .to_string())
}

fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            // The parameters come from the stored PHC string, so hashes made
            // with older cost settings still verify.
            argon2()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

// --- admin seeding -----------------------------------------------------------

/// Seed the default admin account if it does not exist yet.
///
/// The credentials are only required when there is no user to authenticate
/// with: an existing deployment can drop them from its environment.
pub async fn seed_admin(
    db: &DatabaseConnection,
    login: Option<&str>,
    password: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (Some(login), Some(password)) = (login, password) else {
        let existing = Users::find().count(db).await?;
        if existing == 0 {
            return Err("DEFAULT_ADMIN_LOGIN and DEFAULT_ADMIN_PASSWORD must be set to seed the first admin".to_owned().into());
        }
        tracing::warn!(
            "DEFAULT_ADMIN_LOGIN/DEFAULT_ADMIN_PASSWORD not set; skipping admin seeding"
        );
        return Ok(());
    };

    validate_admin_credentials(login, password)?;

    if Users::find()
        .filter(users::Column::Login.eq(login))
        .one(db)
        .await?
        .is_some()
    {
        tracing::info!("admin user already exists; not reseeding");
        return Ok(());
    }

    let password_hash = hash_password(password)?;
    let inserted = Users::insert(users::ActiveModel {
        login: Set(login.to_owned()),
        password_hash: Set(password_hash),
        ..Default::default()
    })
    // Two instances starting at once must not fail on the unique login.
    .on_conflict_do_nothing_on([users::Column::Login])
    .exec(db)
    .await;

    if let Err(err) = inserted {
        // The raw Postgres error can echo the inserted row (password hash
        // included) in its detail, so only log the error category.
        tracing::error!(
            error = ?err.sql_err(),
            "could not seed the default admin user"
        );
        return Err("could not seed the default admin user".to_owned().into());
    }

    tracing::info!("seeded the default admin user");
    Ok(())
}

fn validate_admin_credentials(
    login: &str,
    password: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if login.trim().is_empty()
        || login.chars().count() > MAX_LOGIN_LEN
        || login.chars().any(char::is_control)
    {
        return Err(format!(
            "DEFAULT_ADMIN_LOGIN must be 1..={MAX_LOGIN_LEN} printable characters"
        )
        .into());
    }
    if password.is_empty() || password.chars().count() > MAX_PASSWORD_LEN {
        return Err(
            format!("DEFAULT_ADMIN_PASSWORD must be 1..={MAX_PASSWORD_LEN} characters").into(),
        );
    }
    Ok(())
}

// --- tokens and cookies ------------------------------------------------------

/// Issue an HS256 JWT for `login`. Returns the token and its expiry (unix
/// seconds).
pub fn issue_token(jwt: &JwtConfig, login: &str) -> Result<(String, i64), AppError> {
    let now = Utc::now().timestamp();
    let exp = now.saturating_add(i64::try_from(jwt.ttl.as_secs()).unwrap_or(i64::MAX));
    let claims = Claims {
        sub: login.to_owned(),
        iss: ISSUER.to_owned(),
        iat: now,
        exp,
    };

    let key = EncodingKey::from_secret(&jwt.secret)
        .map_err(|err| AppError::Internal(format!("could not build token key: {err}")))?;
    let token = encode(&Header::new(Algorithm::HS256), &claims, &key)
        .map_err(|err| AppError::Internal(format!("could not issue token: {err}")))?;

    Ok((token, exp))
}

/// Verify a JWT: signature, algorithm, issuer and expiry. Returns the login.
pub fn verify_token(jwt: &JwtConfig, token: &str) -> Option<String> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_required_spec_claims(&["exp", "iss", "sub"]);
    // No clock-skew allowance: an expired token is expired.
    validation.leeway = 0;

    let key = DecodingKey::from_secret(&jwt.secret).ok()?;
    let data = decode::<Claims>(token, &key, &validation).ok()?;

    (!data.claims.sub.is_empty()).then_some(data.claims.sub)
}

/// `Set-Cookie` value carrying the session token.
pub fn session_cookie(token: &str, ttl: Duration, secure: bool) -> String {
    Cookie::build((SESSION_COOKIE, token.to_owned()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(secure)
        .max_age(cookie::time::Duration::seconds(
            i64::try_from(ttl.as_secs()).unwrap_or(i64::MAX),
        ))
        .build()
        .to_string()
}

/// `Set-Cookie` value expiring the session cookie (logout).
pub fn clear_session_cookie(secure: bool) -> String {
    Cookie::build((SESSION_COOKIE, String::new()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(secure)
        .max_age(cookie::time::Duration::ZERO)
        .build()
        .to_string()
}

fn session_token(req: &Request) -> Option<String> {
    let header = req.headers().get(COOKIE)?.to_str().ok()?;
    Cookie::split_parse(header)
        .filter_map(Result::ok)
        .find(|cookie| cookie.name() == SESSION_COOKIE)
        .map(|cookie| cookie.value().to_owned())
}

fn bearer_token(req: &Request) -> Option<String> {
    let header = req.headers().get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim().to_owned())
}

// --- authentication ----------------------------------------------------------

/// Paths that do not require authentication.
///
/// `/auth/login` must be reachable to obtain credentials, and
/// `/auth/logout` only clears the session cookie.
pub fn is_public_path(path: &str) -> bool {
    matches!(path, "/auth/login" | "/auth/logout")
}

/// Middleware accepting a Bearer JWT, a session cookie, or (when enabled)
/// HTTP Basic credentials.
pub async fn require_auth(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if is_public_path(req.uri().path()) {
        return next.run(req).await;
    }

    let ip = client_ip(&req);
    let challenge = challenge(state.enable_basic_auth, is_xhr(&req));

    if let Some(token) = bearer_token(&req).or_else(|| session_token(&req))
        && verify_token(&state.jwt, &token).is_some()
    {
        state.failures.reset(ip);
        return next.run(req).await;
    }

    if !state.enable_basic_auth {
        return unauthorized(challenge, AppError::Unauthorized);
    }

    let Some((login, password)) = req.headers().get(AUTHORIZATION).and_then(parse_basic) else {
        return unauthorized(challenge, AppError::Unauthorized);
    };

    let span = tracing::debug_span!("authenticate");
    match authenticate_throttled(&state, ip, &login, &password)
        .instrument(span)
        .await
    {
        Ok(()) => next.run(req).await,
        Err(err @ (AppError::Unauthorized | AppError::InvalidCredentials)) => {
            unauthorized(challenge, err)
        }
        Err(err) => err.into_response(),
    }
}

/// Whether the request comes from the frontend API client, which marks its
/// calls with `X-Requested-With: XMLHttpRequest`.
fn is_xhr(req: &Request) -> bool {
    req.headers()
        .get("x-requested-with")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("XMLHttpRequest"))
}

/// The `WWW-Authenticate` challenge for a 401, if one should be sent.
///
/// A Basic challenge makes browsers open their native credentials dialog, so
/// frontend API calls never get a challenge. Basic is only advertised when it
/// is enabled; otherwise the JWT scheme is named.
fn challenge(enable_basic_auth: bool, is_xhr: bool) -> Option<&'static str> {
    if is_xhr {
        return None;
    }
    Some(if enable_basic_auth {
        "Basic realm=\"films\", charset=\"UTF-8\""
    } else {
        "Bearer realm=\"films\""
    })
}

fn unauthorized(challenge: Option<&str>, error: AppError) -> Response {
    let mut response = error.into_response();
    if let Some(challenge) = challenge
        && let Ok(value) = HeaderValue::from_str(challenge)
    {
        response
            .headers_mut()
            .insert(axum::http::header::WWW_AUTHENTICATE, value);
    }
    response
}

/// Verify credentials, counting failures against the per-client throttle.
pub async fn authenticate_throttled(
    state: &AppState,
    ip: IpAddr,
    login: &str,
    password: &str,
) -> Result<(), AppError> {
    if state.failures.retry_after(ip).is_some() {
        return Err(too_many_requests(state, ip));
    }

    match authenticate(state, login, password).await? {
        true => {
            state.failures.reset(ip);
            Ok(())
        }
        false => {
            tracing::debug!(%ip, "authentication failed");
            if state.failures.record(ip).is_some() {
                Err(too_many_requests(state, ip))
            } else {
                Err(AppError::InvalidCredentials)
            }
        }
    }
}

/// Verify a login/password pair. Runs the expensive hash check off the async
/// runtime and always performs one verification, even for unknown logins.
async fn authenticate(state: &AppState, login: &str, password: &str) -> Result<bool, AppError> {
    let user = Users::find()
        .filter(users::Column::Login.eq(login))
        .one(&state.db)
        .await?;

    let hash = user
        .as_ref()
        .map(|user| user.password_hash.clone())
        .unwrap_or_else(|| state.dummy_hash.to_string());
    let password = password.to_owned();

    let verified = tokio::task::spawn_blocking(move || verify_password(&hash, &password))
        .await
        .unwrap_or(false);

    Ok(user.is_some() && verified)
}

/// Decode an `Authorization: Basic base64(login:password)` header.
///
/// Passwords may contain `:`, the login may not.
fn parse_basic(header: &HeaderValue) -> Option<(String, String)> {
    let header = header.to_str().ok()?;
    let (scheme, encoded) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }

    let encoded = encoded.trim();
    let decoded = STANDARD
        .decode(encoded)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(encoded))
        .ok()?;
    let decoded = String::from_utf8(decoded).ok()?;
    let (login, password) = decoded.split_once(':')?;

    if login.is_empty() || login.len() > MAX_LOGIN_LEN || password.len() > MAX_PASSWORD_LEN {
        return None;
    }

    Some((login.to_owned(), password.to_owned()))
}

fn too_many_requests(state: &AppState, ip: IpAddr) -> AppError {
    let retry_after = state
        .failures
        .retry_after(ip)
        .unwrap_or_else(|| Duration::from_secs(1));

    AppError::TooManyRequests {
        retry_after_secs: retry_after_secs(retry_after),
    }
}

#[cfg(test)]
mod tests;
