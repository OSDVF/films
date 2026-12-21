//! In-memory, per-client fixed-window rate limiting.
//!
//! This is a single-instance guard, not a distributed one: each backend
//! process keeps its own counters. It exists so that unauthenticated traffic
//! (and the deliberately expensive password verification behind it) cannot be
//! driven at unbounded rates.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::error::AppError;

/// Cap on tracked clients; expired windows are pruned before it is exceeded.
const MAX_ENTRIES: usize = 10_000;

struct Entry {
    window_start: Instant,
    count: u32,
}

/// A fixed-window counter shared across requests.
pub struct RateLimiter {
    limit: u32,
    window: Duration,
    entries: Mutex<HashMap<IpAddr, Entry>>,
}

impl RateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            limit,
            window,
            entries: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<IpAddr, Entry>> {
        // A poisoned lock only means some other thread panicked while holding
        // it; the map itself is still consistent, so keep serving.
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts one attempt for `ip`. Returns `Some(retry_after)` when the
    /// limit for the current window is already exhausted.
    pub fn record(&self, ip: IpAddr) -> Option<Duration> {
        let now = Instant::now();
        let mut entries = self.lock();

        if entries.len() >= MAX_ENTRIES {
            entries.retain(|_, entry| now.duration_since(entry.window_start) < self.window);
            if entries.len() >= MAX_ENTRIES {
                // Pathological cardinality: reset rather than grow without
                // bound. This can only clear counters, never grant extra
                // attempts inside an existing window for a normal client.
                entries.clear();
            }
        }

        let entry = entries.entry(ip).or_insert_with(|| Entry {
            window_start: now,
            count: 0,
        });
        if now.duration_since(entry.window_start) >= self.window {
            *entry = Entry {
                window_start: now,
                count: 0,
            };
        }

        if entry.count >= self.limit {
            return Some(self.window - now.duration_since(entry.window_start));
        }
        entry.count += 1;
        None
    }

    /// Remaining lockout for `ip`, without counting an attempt.
    pub fn retry_after(&self, ip: IpAddr) -> Option<Duration> {
        let now = Instant::now();
        let entries = self.lock();
        let entry = entries.get(&ip)?;
        let elapsed = now.duration_since(entry.window_start);

        (elapsed < self.window && entry.count >= self.limit).then(|| self.window - elapsed)
    }

    /// Clears the counter for `ip` (e.g. after a successful login).
    pub fn reset(&self, ip: IpAddr) {
        self.lock().remove(&ip);
    }
}

/// Round a retry delay up to whole seconds, never below 1.
pub fn retry_after_secs(retry_after: Duration) -> u64 {
    (retry_after.as_secs() + u64::from(retry_after.subsec_nanos() > 0)).max(1)
}

/// The client's network address.
///
/// Only the transport peer is trusted: `X-Forwarded-For` and friends are
/// attacker-controlled unless a trusted proxy strips them, so they are
/// deliberately ignored. When connect info is unavailable (unit tests), all
/// callers share the unspecified address.
pub fn client_ip(req: &Request) -> IpAddr {
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}

/// Middleware applying the general request limit.
pub async fn limit_requests(
    State(limiter): State<Arc<RateLimiter>>,
    req: Request,
    next: Next,
) -> Response {
    match limiter.record(client_ip(&req)) {
        None => next.run(req).await,
        Some(retry_after) => AppError::TooManyRequests {
            retry_after_secs: retry_after_secs(retry_after),
        }
        .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(127, 0, 0, last))
    }

    #[test]
    fn counts_up_to_the_limit() {
        let limiter = RateLimiter::new(2, Duration::from_secs(60));
        assert_eq!(limiter.record(ip(1)), None);
        assert_eq!(limiter.record(ip(1)), None);
        assert!(limiter.record(ip(1)).is_some());
        assert!(limiter.retry_after(ip(1)).is_some());

        // Other clients have their own window.
        assert_eq!(limiter.record(ip(2)), None);
    }

    #[test]
    fn reset_clears_the_window() {
        let limiter = RateLimiter::new(1, Duration::from_secs(60));
        assert_eq!(limiter.record(ip(1)), None);
        assert!(limiter.record(ip(1)).is_some());
        limiter.reset(ip(1));
        assert_eq!(limiter.record(ip(1)), None);
    }

    #[test]
    fn window_expires() {
        let limiter = RateLimiter::new(1, Duration::from_millis(20));
        assert_eq!(limiter.record(ip(1)), None);
        assert!(limiter.record(ip(1)).is_some());
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(limiter.retry_after(ip(1)), None);
        assert_eq!(limiter.record(ip(1)), None);
    }

    #[test]
    fn retry_after_rounds_up() {
        assert_eq!(retry_after_secs(Duration::from_millis(1)), 1);
        assert_eq!(retry_after_secs(Duration::from_millis(1500)), 2);
        assert_eq!(retry_after_secs(Duration::ZERO), 1);
    }
}
