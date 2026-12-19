//! Response content negotiation based on the `Accept` header.

use axum::{
    body::Body,
    extract::{FromRequestParts, Request},
    http::{
        HeaderValue, StatusCode,
        header::{ACCEPT, CONTENT_TYPE},
        request::Parts,
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use prost::Message;
use serde::Serialize;

use crate::consts::{JSON_CONTENT_TYPE, PROTO_CONTENT_TYPE};
use crate::error::protobuf_response;
use crate::proto::ErrorResponse;

/// Response representation requested by the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseFormat {
    Protobuf,
    Json,
}

impl<S> FromRequestParts<S> for ResponseFormat
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(if accepts_json(&parts.headers) {
            Self::Json
        } else {
            Self::Protobuf
        })
    }
}

impl ResponseFormat {
    /// Encode `message` in the negotiated representation.
    pub fn response<M>(self, status: StatusCode, message: &M) -> Response
    where
        M: Message + Serialize,
    {
        match self {
            Self::Protobuf => protobuf_response(status, message),
            Self::Json => json_response(status, message),
        }
    }
}

/// Serialize a message into an `application/json` HTTP response.
pub fn json_response<M: Serialize>(status: StatusCode, message: &M) -> Response {
    let body = serde_json::to_vec(message).expect("serializing a protobuf message is infallible");

    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, JSON_CONTENT_TYPE)
        .body(Body::from(body))
        .expect("valid response")
}

/// Whether the `Accept` header asks for JSON.
fn accepts_json(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|accept| accept.contains(JSON_CONTENT_TYPE))
}

/// Upper bound for buffering an error body during negotiation.
const MAX_ERROR_BODY: usize = 1024 * 1024;

/// Rewrites protobuf error bodies as JSON when the client accepts JSON.
///
/// Success bodies are negotiated by the handlers themselves; errors are
/// produced by `AppError`'s `IntoResponse`, which has no access to the request,
/// so the representation is swapped here.
pub async fn negotiate_errors(req: Request, next: Next) -> Response {
    let wants_json = accepts_json(req.headers());
    let response = next.run(req).await;

    if !wants_json || response.status().is_success() {
        return response;
    }
    let is_protobuf = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        == Some(PROTO_CONTENT_TYPE);
    if !is_protobuf {
        return response;
    }

    let (mut parts, body) = response.into_parts();
    let bytes = match axum::body::to_bytes(body, MAX_ERROR_BODY).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, "error body too large").into_response();
        }
    };

    // Every non-2xx protobuf body is an `ErrorResponse`.
    match ErrorResponse::decode(bytes.as_ref()) {
        Ok(error) => {
            let json = serde_json::to_vec(&error).expect("serializing ErrorResponse is infallible");
            parts
                .headers
                .insert(CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE));
            Response::from_parts(parts, Body::from(json))
        }
        // Not decodable: hand the original body back untouched.
        Err(_) => Response::from_parts(parts, Body::from(bytes)),
    }
}
