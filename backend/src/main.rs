mod api;
mod auth;
mod config;
mod consts;
mod entity;
mod error;
mod format;
mod openapi;
mod payload;
mod proto;
mod ratelimit;
mod schema;
mod security;
mod util;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, Method, StatusCode, header},
    middleware,
};
use sea_orm::{ConnectOptions, Database, DatabaseConnection};
use tower_http::{cors::CorsLayer, set_header::SetResponseHeaderLayer, timeout::TimeoutLayer};
use tracing_subscriber::EnvFilter;

use crate::{
    auth::{AuthState, JwtConfig},
    config::Config,
    ratelimit::RateLimiter,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,films_backend=debug")),
        )
        .init();

    let config = Config::from_env()?;

    let db = connect_with_retry(&config.database_url).await?;
    schema::ensure(&db).await?;
    auth::seed_admin(
        &db,
        config.admin_login.as_deref(),
        config.admin_password.as_deref(),
    )
    .await?;

    // Verified for unknown logins so a missing user costs the same as a wrong
    // password.
    let dummy_hash: Arc<str> = Arc::from(auth::hash_password("not-a-real-password")?);
    let auth_state = AuthState {
        db: db.clone(),
        failures: Arc::new(RateLimiter::new(
            config.auth_failure_limit,
            config.auth_failure_window,
        )),
        dummy_hash,
        jwt: Arc::new(JwtConfig {
            secret: Arc::from(config.jwt_secret.as_bytes()),
            ttl: config.jwt_ttl,
            cookie_secure: config.cookie_secure,
        }),
    };
    let request_limiter = Arc::new(RateLimiter::new(
        config.rate_limit_per_minute,
        Duration::from_secs(60),
    ));

    let cors = CorsLayer::new()
        .allow_origin(config.cors_allowed_origin.clone())
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::ACCEPT, header::AUTHORIZATION, header::CONTENT_TYPE])
        // Required for the session cookie to be sent by a browser SPA on a
        // different origin; `allow_origin` is a single explicit origin, never
        // a wildcard, when credentials are allowed.
        .allow_credentials(true)
        .max_age(Duration::from_secs(3600));

    let app = Router::new()
        .merge(api::router(config.enable_docs))
        // Innermost: only authenticated requests reach a handler.
        .layer(middleware::from_fn_with_state(
            auth_state.clone(),
            auth::require_auth,
        ))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            config.request_timeout,
        ))
        .layer(middleware::from_fn_with_state(
            config.allowed_hosts.clone(),
            security::check_host,
        ))
        .layer(middleware::from_fn_with_state(
            request_limiter,
            ratelimit::limit_requests,
        ))
        .layer(middleware::from_fn(format::negotiate))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        // Outermost HTTP layer: answers CORS preflights before auth/host
        // checks (preflights carry no credentials).
        .layer(cors)
        .layer(DefaultBodyLimit::max(config.max_body_bytes))
        .with_state(auth_state);

    let listener = tokio::net::TcpListener::bind(config.addr).await?;
    tracing::info!("listening on http://{}", config.addr);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

/// The database may still be coming up (docker compose / `bun run infra`),
/// so retry the connection for a few seconds before giving up.
async fn connect_with_retry(
    database_url: &str,
) -> Result<DatabaseConnection, Box<dyn std::error::Error>> {
    const MAX_ATTEMPTS: u32 = 30;

    let mut options = ConnectOptions::new(database_url.to_owned());
    options
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(2))
        // Query text is internal detail and may echo values on errors; the
        // application logs what it needs itself.
        .sqlx_logging(false);

    for attempt in 1..=MAX_ATTEMPTS {
        match Database::connect(options.clone()).await {
            Ok(db) => return Ok(db),
            Err(err) if attempt < MAX_ATTEMPTS => {
                tracing::warn!(
                    "database not reachable yet (attempt {attempt}/{MAX_ATTEMPTS}): {}",
                    redact_database_error(&err.to_string(), database_url)
                );
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            Err(err) => {
                tracing::error!(
                    "could not connect to database: {}",
                    redact_database_error(&err.to_string(), database_url)
                );
                return Err("could not connect to database".to_owned().into());
            }
        }
    }

    unreachable!("loop in connect_with_retry either returns or panics")
}

/// Connection errors can echo the DSN (including its password), so strip both
/// the full URL and the bare password before anything is logged.
fn redact_database_error(message: &str, database_url: &str) -> String {
    let mut redacted = message.replace(database_url, "<database-url>");

    let password = database_url
        .split_once("://")
        .map(|(_, rest)| rest)
        .and_then(|rest| rest.split_once('@'))
        .map(|(userinfo, _)| userinfo)
        .and_then(|userinfo| userinfo.split_once(':'))
        .map(|(_, password)| password)
        .filter(|password| !password.is_empty());

    if let Some(password) = password {
        redacted = redacted.replace(password, "<redacted>");
    }
    redacted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_errors_are_redacted() {
        let url = "postgres://user:supersecret@localhost:5432/films";
        let message = format!("Connection Error: The connection string '{url}' cannot be parsed.");
        let redacted = redact_database_error(&message, url);
        assert!(!redacted.contains("supersecret"));
        assert!(!redacted.contains(url));

        // A reformatted URL still must not leak the password.
        let reformatted = "failed to connect as user with password supersecret";
        assert!(!redact_database_error(reformatted, url).contains("supersecret"));
    }
}
