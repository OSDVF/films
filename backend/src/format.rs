//! Response encoding and content negotiation based on the `Accept` header.

use std::sync::Arc;

use axum::{
    body::Body,
    extract::Request,
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{ACCEPT, CONTENT_TYPE, VARY},
    },
    middleware::Next,
    response::Response,
};
use prost::Message;
use serde::Serialize;

use crate::consts::{JSON_CONTENT_TYPE, PROTO_CONTENT_TYPE};

/// Type-erased JSON encoder attached to a response by [`api_response`].
///
/// Extensions must be `Clone`, hence the `Arc`. The encoder returns `None`
/// when the message cannot be represented as JSON, in which case the
/// protobuf body is kept.
#[derive(Clone)]
struct JsonBody(Arc<dyn Fn() -> Option<Vec<u8>> + Send + Sync>);

/// Serialize a protobuf message into an HTTP response.
pub fn protobuf_response<M: Message>(status: StatusCode, message: &M) -> Response {
    let mut buf = Vec::with_capacity(message.encoded_len());
    // Writing into a `Vec` never fails.
    message
        .encode(&mut buf)
        .expect("encoding into a Vec is infallible");

    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, PROTO_CONTENT_TYPE)
        .body(Body::from(buf))
        .expect("valid response")
}

/// Build a protobuf response that [`negotiate`] can re-encode as JSON.
///
/// This is the single construction point for API payloads, used both by
/// handlers and by `AppError`'s `IntoResponse`. The message is encoded as
/// protobuf right away and moved into a lazy JSON encoder, so JSON
/// serialization only happens if the client actually asks for it.
pub fn api_response<M>(status: StatusCode, message: M) -> Response
where
    M: Message + Serialize + Send + Sync + 'static,
{
    let mut response = protobuf_response(status, &message);
    // The body depends on `Accept`, so caches must key on it.
    response
        .headers_mut()
        .append(VARY, HeaderValue::from_static("accept"));
    response.extensions_mut().insert(JsonBody(Arc::new(move || {
        serde_json::to_vec(&message).ok()
    })));
    response
}

/// The quality (`q` value, default 1.0) the `Accept` header assigns to
/// `media_type`, taking wildcards into account. `0.0` means not acceptable.
fn accepted_quality(accept: &str, media_type: &str) -> f32 {
    let (wanted_type, wanted_subtype) = media_type.split_once('/').unwrap_or((media_type, ""));

    accept
        .split(',')
        .filter_map(|entry| {
            let mut parts = entry.split(';');
            let range = parts.next()?.trim().to_ascii_lowercase();
            let (range_type, range_subtype) = range.split_once('/')?;
            if range_type != wanted_type && range_type != "*"
                || range_subtype != wanted_subtype && range_subtype != "*"
            {
                return None;
            }

            let q = parts
                .filter_map(|param| param.trim().split_once('='))
                .find(|(key, _)| key.trim().eq_ignore_ascii_case("q"))
                .and_then(|(_, value)| value.trim().parse::<f32>().ok())
                .filter(|q| (0.0..=1.0).contains(q))
                .unwrap_or(1.0);

            Some(q)
        })
        .fold(None, |best: Option<f32>, q| {
            Some(best.map_or(q, |b| b.max(q)))
        })
        .unwrap_or(0.0)
}

/// Whether the `Accept` header prefers JSON over the protobuf default.
///
/// Ties go to protobuf, which is the API's documented default response.
fn accepts_json(headers: &HeaderMap) -> bool {
    let accept = headers
        .get_all(ACCEPT)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    if accept.is_empty() {
        return false;
    }

    let json = accepted_quality(&accept, JSON_CONTENT_TYPE);
    let protobuf = accepted_quality(&accept, PROTO_CONTENT_TYPE);

    json > 0.0 && json > protobuf
}

/// Re-encodes API payloads as JSON when the request's `Accept` header asks
/// for it. Responses without a [`JsonBody`] extension pass through untouched.
pub async fn negotiate(req: Request, next: Next) -> Response {
    let wants_json = accepts_json(req.headers());
    let mut response = next.run(req).await;

    if !wants_json {
        return response;
    }
    let Some(JsonBody(to_json)) = response.extensions_mut().remove::<JsonBody>() else {
        return response;
    };
    let Some(json) = to_json() else {
        // Not representable as JSON (does not contain JsonBody extension): keep the protobuf body.
        return response;
    };

    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE));
    *response.body_mut() = Body::from(json);
    response
}

#[cfg(test)]
mod tests {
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
}
