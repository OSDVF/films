use super::*;

#[test]
fn name_validation() {
    assert!(validate_name("Dune".into()).is_ok());
    assert!(validate_name("".into()).is_err());
    assert!(validate_name("   ".into()).is_err());
    assert!(validate_name("x".repeat(MAX_NAME_LEN)).is_ok());
    assert!(validate_name("x".repeat(MAX_NAME_LEN + 1)).is_err());
    assert!(validate_name("bad\u{0}name".into()).is_err());
    assert!(validate_name("bad\nname".into()).is_err());
}

#[test]
fn rating_validation() {
    for rating in 0..=5 {
        assert!(validate_rating(rating, 5).is_ok());
    }
    assert!(validate_rating(-1, 5).is_err());
    assert!(validate_rating(6, 5).is_err());
    assert!(validate_rating(i32::MIN, 5).is_err());
    assert!(validate_rating(i32::MAX, 5).is_err());

    // The ceiling is configurable.
    for rating in 0..=8 {
        assert!(validate_rating(rating, 8).is_ok());
    }
    assert!(validate_rating(9, 8).is_err());
    assert!(validate_rating(5, 1).is_err());
    assert!(validate_rating(0, 1).is_ok());
}

#[test]
fn description_validation() {
    assert!(validate_description("".into()).is_ok());
    assert!(validate_description("line one\nline two\ttabbed".into()).is_ok());
    assert!(validate_description("x".repeat(MAX_DESCRIPTION_LEN)).is_ok());
    assert!(validate_description("x".repeat(MAX_DESCRIPTION_LEN + 1)).is_err());
    assert!(validate_description("bell\u{7}".into()).is_err());
}
