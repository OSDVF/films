use super::*;
use axum::http::HeaderValue;

fn headers(accept: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_str(accept).unwrap());
    headers
}

#[test]
fn accept_negotiation() {
    assert!(!accepts_json(&HeaderMap::new()));
    assert!(!accepts_json(&headers("*/*")));
    assert!(!accepts_json(&headers("application/x-protobuf")));
    assert!(accepts_json(&headers("application/json")));
    assert!(accepts_json(&headers("application/json; charset=utf-8")));
    assert!(!accepts_json(&headers("application/json;q=0")));
    assert!(accepts_json(&headers("application/json;q=0.9, */*;q=0.5")));
    assert!(!accepts_json(&headers(
        "application/json, application/x-protobuf"
    )));
    assert!(accepts_json(&headers("application/json, text/plain")));
    assert!(!accepts_json(&headers("application/*")));
    assert!(!accepts_json(&headers("text/html")));
}

#[test]
fn api_responses_vary_on_accept() {
    let response = api_response(
        StatusCode::OK,
        crate::proto::ErrorResponse {
            message: "x".into(),
        },
    );
    assert_eq!(response.headers().get(VARY).unwrap(), "accept");
}
