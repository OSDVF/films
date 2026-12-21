//! Host header validation.
//!
//! Browsers send the URL's host in `Host`, so requiring it to be one of the
//! configured names blocks DNS-rebinding attacks where `attacker.example`
//! resolves to this server's address but the browser still believes it is
//! talking to `attacker.example`.

use std::net::IpAddr;

use axum::{
    extract::{Request, State},
    http::header::HOST,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::error::AppError;

/// Rejects requests whose `Host` is not in the allow list.
pub async fn check_host(
    State(allowed_hosts): State<Vec<String>>,
    req: Request,
    next: Next,
) -> Response {
    let host = req
        .headers()
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .map(host_only);

    match host {
        Some(host)
            if allowed_hosts
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(host)) =>
        {
            next.run(req).await
        }
        Some(_) => AppError::Forbidden("host not allowed".into()).into_response(),
        None => AppError::BadRequest("missing or invalid Host header".into()).into_response(),
    }
}

/// Strip the port from a `Host` header value (`example.com:8080`, `[::1]:80`).
fn host_only(host: &str) -> &str {
    let host = host.trim();

    // A bare IP (including bare IPv6) has no port to strip.
    if host.parse::<IpAddr>().is_ok() {
        return host;
    }
    if let Some(rest) = host.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ports() {
        assert_eq!(host_only("localhost"), "localhost");
        assert_eq!(host_only("localhost:8080"), "localhost");
        assert_eq!(host_only("127.0.0.1:8080"), "127.0.0.1");
        assert_eq!(host_only("[::1]:8080"), "::1");
        assert_eq!(host_only("::1"), "::1");
        assert_eq!(host_only("example.com"), "example.com");
    }
}
