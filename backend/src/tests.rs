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
