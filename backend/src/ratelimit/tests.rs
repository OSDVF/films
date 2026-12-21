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
