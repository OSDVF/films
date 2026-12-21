use super::*;

#[test]
fn content_type_classification() {
    assert_eq!(body_format(None).unwrap(), BodyFormat::Protobuf);
    assert_eq!(
        body_format(Some("application/x-protobuf")).unwrap(),
        BodyFormat::Protobuf
    );
    assert_eq!(
        body_format(Some("application/json; charset=utf-8")).unwrap(),
        BodyFormat::Json
    );
    assert_eq!(
        body_format(Some("Application/JSON")).unwrap(),
        BodyFormat::Json
    );
    assert!(body_format(Some("text/plain")).is_err());
    assert!(body_format(Some("application/jsonp")).is_err());
    assert!(body_format(Some("application/x-protobuf-extra")).is_err());
}
