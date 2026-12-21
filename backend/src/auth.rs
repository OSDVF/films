//! Password hashing, admin seeding and HTTP Basic authentication.
//!
//! Passwords are never stored or logged: the `users` table only holds an
//! Argon2id PHC string (salted, one-way). The single admin account is seeded
//! from `DEFAULT_ADMIN_LOGIN`/`DEFAULT_ADMIN_PASSWORD` at startup when it does
//! not exist yet; there is deliberately no user management API.

use std::{net::IpAddr, sync::Arc, time::Duration};

use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    extract::{Request, State},
    http::{HeaderValue, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, Set};
use tracing::Instrument;

use crate::{
    consts::{MAX_LOGIN_LEN, MAX_PASSWORD_LEN},
    entity::users::{self, Entity as Users},
    error::AppError,
    ratelimit::{RateLimiter, client_ip, retry_after_secs},
};

/// State shared by the authentication middleware.
#[derive(Clone)]
pub struct AuthState {
    pub db: DatabaseConnection,
    /// Throttles failed attempts per client address; each attempt costs an
    /// Argon2 verification, which must not be driveable at will.
    pub failures: Arc<RateLimiter>,
    /// Hash verified for unknown logins so that a missing user costs the same
    /// as a wrong password.
    pub dummy_hash: Arc<str>,
}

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

/// Middleware requiring valid HTTP Basic credentials on every request.
pub async fn require_auth(State(state): State<AuthState>, req: Request, next: Next) -> Response {
    let ip = client_ip(&req);

    if state.failures.retry_after(ip).is_some() {
        return too_many_requests(&state, ip);
    }

    let Some((login, password)) = req.headers().get(AUTHORIZATION).and_then(parse_basic) else {
        return AppError::Unauthorized.into_response();
    };

    let span = tracing::debug_span!("authenticate");
    match authenticate(&state, &login, &password)
        .instrument(span)
        .await
    {
        Ok(true) => {
            state.failures.reset(ip);
            next.run(req).await
        }
        Ok(false) => {
            tracing::debug!(%ip, "authentication failed");
            if state.failures.record(ip).is_some() {
                return too_many_requests(&state, ip);
            }
            AppError::Unauthorized.into_response()
        }
        Err(err) => err.into_response(),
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

fn too_many_requests(state: &AuthState, ip: IpAddr) -> Response {
    let retry_after = state
        .failures
        .retry_after(ip)
        .unwrap_or_else(|| Duration::from_secs(1));

    AppError::TooManyRequests {
        retry_after_secs: retry_after_secs(retry_after),
    }
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basic(credentials: &str) -> HeaderValue {
        let encoded = STANDARD.encode(credentials);
        HeaderValue::from_str(&format!("Basic {encoded}")).unwrap()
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
}
