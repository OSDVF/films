//! Process configuration, read once from the environment at startup.
//!
//! Everything has a safe default except the database URL (and the admin
//! credentials once the user table is empty), so a missing variable fails
//! closed with a clear message instead of silently falling back to a
//! credential-bearing default.

use std::{env, fmt::Display, net::SocketAddr, str::FromStr, time::Duration};

use axum::http::HeaderValue;

use crate::consts::DEFAULT_ADDR;

#[derive(Debug)]
pub struct ConfigError(String);

impl ConfigError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "configuration error: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub addr: SocketAddr,
    pub cors_allowed_origin: HeaderValue,
    pub allowed_hosts: Vec<String>,
    pub enable_docs: bool,
    pub admin_login: Option<String>,
    pub admin_password: Option<String>,
    pub jwt_secret: String,
    pub jwt_ttl: Duration,
    pub cookie_secure: bool,
    /// Whether HTTP Basic credentials are accepted (`ENABLE_BASIC_AUTH`).
    pub enable_basic_auth: bool,
    /// Widest accepted range of the statistics endpoint (`MAX_STATISTICS_MONTHS`).
    pub max_statistics_months: i64,
    /// Highest accepted rating (`MAX_RATING`, default 5).
    pub max_rating: i32,
    pub rate_limit_per_minute: u32,
    pub auth_failure_limit: u32,
    pub auth_failure_window: Duration,
    pub request_timeout: Duration,
    pub max_body_bytes: usize,
}

/// Manual `Debug`: the database URL and the admin password must never end up
/// in a log line.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"<redacted>")
            .field("addr", &self.addr)
            .field("cors_allowed_origin", &self.cors_allowed_origin)
            .field("allowed_hosts", &self.allowed_hosts)
            .field("enable_docs", &self.enable_docs)
            .field("admin_login", &self.admin_login)
            .field(
                "admin_password",
                &self.admin_password.as_ref().map(|_| "<redacted>"),
            )
            .field("jwt_secret", &"<redacted>")
            .field("jwt_ttl", &self.jwt_ttl)
            .field("cookie_secure", &self.cookie_secure)
            .field("enable_basic_auth", &self.enable_basic_auth)
            .field("max_statistics_months", &self.max_statistics_months)
            .field("max_rating", &self.max_rating)
            .field("rate_limit_per_minute", &self.rate_limit_per_minute)
            .field("auth_failure_limit", &self.auth_failure_limit)
            .field("auth_failure_window", &self.auth_failure_window)
            .field("request_timeout", &self.request_timeout)
            .field("max_body_bytes", &self.max_body_bytes)
            .finish()
    }
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let database_url =
            env_var("DATABASE_URL").ok_or_else(|| ConfigError::new("DATABASE_URL is required"))?;

        let addr = match env_var("ADDR") {
            Some(addr) => addr
                .parse()
                .map_err(|err| ConfigError::new(format!("ADDR is invalid: {err}")))?,
            None => DEFAULT_ADDR
                .parse()
                .expect("DEFAULT_ADDR is a valid socket address"),
        };

        let cors_origin =
            env_var("CORS_ALLOWED_ORIGIN").unwrap_or_else(|| "http://localhost:5173".to_owned());
        let cors_allowed_origin = HeaderValue::from_str(&cors_origin)
            .map_err(|_| ConfigError::new("CORS_ALLOWED_ORIGIN is not a valid header value"))?;

        let allowed_hosts = env_var("ALLOWED_HOSTS")
            .map(|hosts| {
                hosts
                    .split(',')
                    .map(|host| host.trim().to_ascii_lowercase())
                    .filter(|host| !host.is_empty())
                    .collect::<Vec<_>>()
            })
            .filter(|hosts| !hosts.is_empty())
            .unwrap_or_else(|| {
                vec![
                    "localhost".to_owned(),
                    "127.0.0.1".to_owned(),
                    "::1".to_owned(),
                ]
            });

        Self {
            database_url,
            addr,
            cors_allowed_origin,
            allowed_hosts,
            enable_docs: parse_bool("ENABLE_DOCS", false)?,
            admin_login: env_var("DEFAULT_ADMIN_LOGIN"),
            admin_password: env_var("DEFAULT_ADMIN_PASSWORD"),
            jwt_secret: env_var("JWT_SECRET")
                .ok_or_else(|| ConfigError::new("JWT_SECRET is required"))?,
            jwt_ttl: Duration::from_secs(parse_or("JWT_TTL_SECS", 3600)?),
            cookie_secure: parse_bool("COOKIE_SECURE", true)?,
            enable_basic_auth: parse_bool("ENABLE_BASIC_AUTH", false)?,
            max_statistics_months: parse_or("MAX_STATISTICS_MONTHS", 12)?,
            max_rating: parse_or("MAX_RATING", 5)?,
            rate_limit_per_minute: parse_or("RATE_LIMIT_PER_MINUTE", 120)?,
            auth_failure_limit: parse_or("AUTH_FAILURE_LIMIT", 10)?,
            auth_failure_window: Duration::from_secs(parse_or("AUTH_FAILURE_WINDOW_SECS", 300)?),
            request_timeout: Duration::from_secs(parse_or("REQUEST_TIMEOUT_SECS", 30)?),
            max_body_bytes: parse_or("MAX_BODY_BYTES", 1024 * 1024)?,
        }
        .validated()
    }

    /// Rejects values that would silently disable the service (a limit of
    /// zero, for example, would reject every request).
    fn validated(self) -> Result<Self, ConfigError> {
        if self.jwt_secret.len() < 32 {
            return Err(ConfigError::new(
                "JWT_SECRET must be at least 32 characters",
            ));
        }
        if self.jwt_ttl.is_zero() {
            return Err(ConfigError::new("JWT_TTL_SECS must be > 0"));
        }
        if self.max_statistics_months < 1 {
            return Err(ConfigError::new("MAX_STATISTICS_MONTHS must be > 0"));
        }
        // The rating is a small "stars" scale; the cap keeps the histogram,
        // legend and star rendering usable.
        if !(1..=10).contains(&self.max_rating) {
            return Err(ConfigError::new("MAX_RATING must be between 1 and 10"));
        }
        if self.rate_limit_per_minute == 0 {
            return Err(ConfigError::new("RATE_LIMIT_PER_MINUTE must be > 0"));
        }
        if self.auth_failure_limit == 0 {
            return Err(ConfigError::new("AUTH_FAILURE_LIMIT must be > 0"));
        }
        if self.auth_failure_window.is_zero() {
            return Err(ConfigError::new("AUTH_FAILURE_WINDOW_SECS must be > 0"));
        }
        if self.request_timeout.is_zero() {
            return Err(ConfigError::new("REQUEST_TIMEOUT_SECS must be > 0"));
        }
        if self.max_body_bytes == 0 {
            return Err(ConfigError::new("MAX_BODY_BYTES must be > 0"));
        }
        Ok(self)
    }
}

/// An environment variable, treating blank values as unset.
fn env_var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn parse_or<T>(name: &str, default: T) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: Display,
{
    match env_var(name) {
        None => Ok(default),
        Some(value) => value
            .parse()
            .map_err(|err| ConfigError::new(format!("{name} is invalid: {err}"))),
    }
}

fn parse_bool(name: &str, default: bool) -> Result<bool, ConfigError> {
    match env_var(name)
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        None => Ok(default),
        Some("1" | "true" | "yes" | "on") => Ok(true),
        Some("0" | "false" | "no" | "off") => Ok(false),
        Some(other) => Err(ConfigError::new(format!(
            "{name} must be a boolean, got `{other}`"
        ))),
    }
}
