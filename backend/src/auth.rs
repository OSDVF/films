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
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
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
pub struct AuthState {
    pub db: DatabaseConnection,
    /// Throttles failed attempts per client address; each attempt costs an
    /// Argon2 verification, which must not be driveable at will.
    pub failures: Arc<RateLimiter>,
    /// Hash verified for unknown logins so that a missing user costs the same
    /// as a wrong password.
    pub dummy_hash: Arc<str>,
    pub jwt: Arc<JwtConfig>,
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

/// Hash a password with Argon2id and a fresh random salt.
pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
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

    let key = EncodingKey::from_secret(&jwt.secret);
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

    let key = DecodingKey::from_secret(&jwt.secret);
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

/// Middleware accepting a Bearer JWT, a session cookie, or HTTP Basic
/// credentials.
pub async fn require_auth(State(state): State<AuthState>, req: Request, next: Next) -> Response {
    if is_public_path(req.uri().path()) {
        return next.run(req).await;
    }

    let ip = client_ip(&req);

    if let Some(token) = bearer_token(&req).or_else(|| session_token(&req))
        && verify_token(&state.jwt, &token).is_some()
    {
        state.failures.reset(ip);
        return next.run(req).await;
    }

    let Some((login, password)) = req.headers().get(AUTHORIZATION).and_then(parse_basic) else {
        return AppError::Unauthorized.into_response();
    };

    let span = tracing::debug_span!("authenticate");
    match authenticate_throttled(&state, ip, &login, &password)
        .instrument(span)
        .await
    {
        Ok(()) => next.run(req).await,
        Err(err) => err.into_response(),
    }
}

/// Verify credentials, counting failures against the per-client throttle.
pub async fn authenticate_throttled(
    state: &AuthState,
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
                Err(AppError::Unauthorized)
            }
        }
    }
}

/// Verify a login/password pair. Runs the expensive hash check off the async
/// runtime and always performs one verification, even for unknown logins.
async fn authenticate(state: &AuthState, login: &str, password: &str) -> Result<bool, AppError> {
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

fn too_many_requests(state: &AuthState, ip: IpAddr) -> AppError {
    let retry_after = state
        .failures
        .retry_after(ip)
        .unwrap_or_else(|| Duration::from_secs(1));

    AppError::TooManyRequests {
        retry_after_secs: retry_after_secs(retry_after),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basic(credentials: &str) -> HeaderValue {
        let encoded = STANDARD.encode(credentials);
        HeaderValue::from_str(&format!("Basic {encoded}")).unwrap()
    }

    fn jwt_config(secret: &str, ttl: Duration) -> JwtConfig {
        JwtConfig {
            secret: Arc::from(secret.as_bytes()),
            ttl,
            cookie_secure: false,
        }
    }

    #[test]
    fn parses_basic_credentials() {
        assert_eq!(
            parse_basic(&basic("admin:secret")),
            Some(("admin".to_owned(), "secret".to_owned()))
        );
        // Passwords may contain colons.
        assert_eq!(
            parse_basic(&basic("admin:a:b:c")),
            Some(("admin".to_owned(), "a:b:c".to_owned()))
        );
        // Missing password is allowed by parsing (it just fails verification).
        assert_eq!(
            parse_basic(&basic("admin:")),
            Some(("admin".to_owned(), String::new()))
        );
    }

    #[test]
    fn rejects_malformed_headers() {
        assert_eq!(parse_basic(&HeaderValue::from_static("Bearer abc")), None);
        assert_eq!(parse_basic(&HeaderValue::from_static("Basic !!!")), None);
        assert_eq!(parse_basic(&HeaderValue::from_static("Basic")), None);
        assert_eq!(parse_basic(&basic("no-colon")), None);
        assert_eq!(parse_basic(&basic(":empty-login")), None);
    }

    #[test]
    fn hashes_verify() {
        let hash = hash_password("correct horse").unwrap();
        assert!(verify_password(&hash, "correct horse"));
        assert!(!verify_password(&hash, "wrong horse"));
        assert!(!verify_password("not-a-hash", "correct horse"));
        // The stored value is a PHC string, not the password.
        assert!(hash.starts_with("$argon2"));
        assert!(!hash.contains("correct horse"));
    }

    #[test]
    fn issues_and_verifies_tokens() {
        let jwt = jwt_config(
            "a-secret-that-is-long-enough-for-tests",
            Duration::from_secs(60),
        );
        let (token, exp) = issue_token(&jwt, "admin").unwrap();
        assert!(exp > Utc::now().timestamp());
        assert_eq!(verify_token(&jwt, &token), Some("admin".to_owned()));

        // A different secret must not verify the token.
        let other = jwt_config(
            "another-secret-that-is-long-enough!!",
            Duration::from_secs(60),
        );
        assert_eq!(verify_token(&other, &token), None);
        // Garbage is rejected.
        assert_eq!(verify_token(&jwt, "not.a.token"), None);
    }

    #[test]
    fn rejects_expired_and_foreign_tokens() {
        let jwt = jwt_config(
            "a-secret-that-is-long-enough-for-tests",
            Duration::from_secs(60),
        );
        let key = EncodingKey::from_secret(&jwt.secret);

        let expired = Claims {
            sub: "admin".to_owned(),
            iss: ISSUER.to_owned(),
            iat: 0,
            exp: Utc::now().timestamp() - 10,
        };
        let token = encode(&Header::new(Algorithm::HS256), &expired, &key).unwrap();
        assert_eq!(verify_token(&jwt, &token), None);

        let foreign = Claims {
            sub: "admin".to_owned(),
            iss: "someone-else".to_owned(),
            iat: Utc::now().timestamp(),
            exp: Utc::now().timestamp() + 60,
        };
        let token = encode(&Header::new(Algorithm::HS256), &foreign, &key).unwrap();
        assert_eq!(verify_token(&jwt, &token), None);
    }

    #[test]
    fn cookies_round_trip() {
        let cookie = session_cookie("token-value", Duration::from_secs(120), true);
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("SameSite=Strict"));
        assert!(cookie.contains("Secure"));
        assert!(cookie.contains("Max-Age=120"));

        let parsed: Cookie = Cookie::parse(cookie).unwrap();
        assert_eq!(parsed.name(), SESSION_COOKIE);
        assert_eq!(parsed.value(), "token-value");

        let cleared = clear_session_cookie(false);
        assert!(cleared.contains("Max-Age=0"));
        assert!(!cleared.contains("Secure"));
    }

    #[test]
    fn public_paths() {
        assert!(is_public_path("/auth/login"));
        assert!(is_public_path("/auth/logout"));
        assert!(!is_public_path("/record"));
        assert!(!is_public_path("/docs"));
        assert!(!is_public_path("/auth/login/other"));
    }
}
