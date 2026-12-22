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
    // The stored value is a PHC string, not the password, and it embeds the
    // current cost parameters.
    assert!(hash.starts_with(&format!(
        "$argon2id$v=19$m={ARGON2_M_COST},t={ARGON2_T_COST},p={ARGON2_P_COST}$"
    )));
    assert!(!hash.contains("correct horse"));
}

/// Not part of the regular suite: prints the cost of one hash so the
/// `ARGON2_*` parameters can be re-tuned to the hardware. Run with
/// `cargo test --release argon2_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing benchmark, run explicitly when tuning Argon2 parameters"]
fn argon2_timing() {
    let started = std::time::Instant::now();
    let hash = hash_password("benchmark").unwrap();
    let elapsed = started.elapsed();
    println!("Argon2id m={ARGON2_M_COST} KiB t={ARGON2_T_COST} p={ARGON2_P_COST}: {elapsed:?}");
    assert!(verify_password(&hash, "benchmark"));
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
    let key = EncodingKey::from_secret(&jwt.secret).unwrap();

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
fn challenges_only_non_api_clients() {
    assert_eq!(
        challenge(true, false),
        Some("Basic realm=\"films\", charset=\"UTF-8\"")
    );
    assert_eq!(challenge(false, false), Some("Bearer realm=\"films\""));
    // The SPA marks its requests with X-Requested-With: XMLHttpRequest.
    assert_eq!(challenge(true, true), None);
    assert_eq!(challenge(false, true), None);
}

#[test]
fn public_paths() {
    assert!(is_public_path("/auth/login"));
    assert!(is_public_path("/auth/logout"));
    assert!(!is_public_path("/record"));
    assert!(!is_public_path("/docs"));
    assert!(!is_public_path("/auth/login/other"));
}
