//! Response encoding and content negotiation based on the `Accept` header.

use std::sync::Arc;

use axum::{
    body::Body,
    extract::Request,
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{ACCEPT, CONTENT_TYPE},
    },
    middleware::Next,
    response::Response,
};
use prost::Message;
use serde::Serialize;

use crate::consts::{JSON_CONTENT_TYPE, PROTO_CONTENT_TYPE};

/// Type-erased JSON encoder attached to a response by [`api_response`].
///
/// Extensions must be `Clone`, hence the `Arc`.
#[derive(Clone)]
struct JsonBody(Arc<dyn Fn() -> Vec<u8> + Send + Sync>);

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
    response.extensions_mut().insert(JsonBody(Arc::new(move || {
        serde_json::to_vec(&message).expect("serializing a protobuf message is infallible")
    })));
    response
}

/// Whether the `Accept` header asks for JSON.
fn accepts_json(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|accept| accept.contains(JSON_CONTENT_TYPE))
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

    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE));
    *response.body_mut() = Body::from(to_json());
    response
}
