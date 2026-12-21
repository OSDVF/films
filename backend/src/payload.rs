//! Request extraction: body payloads (protobuf or JSON) and path/query
//! parameters with rejections mapped onto the API's `ErrorResponse` shape.

use axum::{
    body::Bytes,
    extract::{
        FromRequest, FromRequestParts, Path, Query, Request,
        rejection::{PathRejection, QueryRejection},
    },
    http::{header::CONTENT_TYPE, request::Parts},
};
use prost::Message;
use serde::de::DeserializeOwned;

use crate::consts::{JSON_CONTENT_TYPE, PROTO_CONTENT_TYPE};
use crate::error::AppError;

/// The wire format of a request body, selected by `Content-Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BodyFormat {
    Protobuf,
    Json,
}

/// Extracts and decodes a request payload from either
/// `application/x-protobuf` (the default) or `application/json`.
pub struct Payload<M>(pub M);

impl<S, M> FromRequest<S> for Payload<M>
where
    S: Send + Sync,
    M: Message + Default + DeserializeOwned,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let content_type = match req.headers().get(CONTENT_TYPE) {
            Some(value) => Some(value.to_str().map_err(|_| {
                AppError::UnsupportedMediaType("content-type header is not valid ASCII".into())
            })?),
            None => None,
        };
        let format = body_format(content_type)?;

        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|err| AppError::BadRequest(format!("could not read request body: {err}")))?;

        let payload = match format {
            BodyFormat::Json => serde_json::from_slice(&bytes).map_err(|err| {
                AppError::BadRequest(format!("request body is not valid JSON: {err}"))
            })?,
            BodyFormat::Protobuf => M::decode(bytes.as_ref()).map_err(|err| {
                AppError::BadRequest(format!(
                    "request body is not a valid protobuf message: {err}"
                ))
            })?,
        };

        Ok(Self(payload))
    }
}

/// Classify a `Content-Type` header value.
///
/// Parameters (`; charset=...`) are ignored, but the media type itself must
/// match exactly: a missing header means protobuf (the API's default),
/// anything unknown is rejected with `415` instead of being guessed at.
fn body_format(content_type: Option<&str>) -> Result<BodyFormat, AppError> {
    let Some(raw) = content_type else {
        return Ok(BodyFormat::Protobuf);
    };
    let media_type = raw
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    match media_type.as_str() {
        "" => Ok(BodyFormat::Protobuf),
        m if m == PROTO_CONTENT_TYPE => Ok(BodyFormat::Protobuf),
        m if m == JSON_CONTENT_TYPE => Ok(BodyFormat::Json),
        other => Err(AppError::UnsupportedMediaType(format!(
            "unsupported content type `{other}`; expected {PROTO_CONTENT_TYPE} or {JSON_CONTENT_TYPE}"
        ))),
    }
}

/// `Path<T>` whose rejection is an [`AppError`] (and therefore an
/// `ErrorResponse` body) instead of axum's plain-text default.
pub struct ApiPath<T>(pub T);

impl<S, T> FromRequestParts<S> for ApiPath<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Path::<T>::from_request_parts(parts, state)
            .await
            .map(|Path(value)| Self(value))
            .map_err(|err: PathRejection| AppError::BadRequest(err.body_text()))
    }
}

/// `Query<T>` whose rejection is an [`AppError`] (and therefore an
/// `ErrorResponse` body) instead of axum's plain-text default.
pub struct ApiQuery<T>(pub T);

impl<S, T> FromRequestParts<S> for ApiQuery<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Query::<T>::from_request_parts(parts, state)
            .await
            .map(|Query(value)| Self(value))
            .map_err(|err: QueryRejection| AppError::BadRequest(err.body_text()))
    }
}

#[cfg(test)]
mod tests {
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
}
