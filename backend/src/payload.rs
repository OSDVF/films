//! Request body extractor that accepts both protobuf and JSON payloads.

use axum::{
    body::Bytes,
    extract::{FromRequest, Request},
    http::header::CONTENT_TYPE,
};
use prost::Message;
use serde::de::DeserializeOwned;

use crate::consts::JSON_CONTENT_TYPE;
use crate::error::AppError;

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
        let content_type = req
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);

        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|err| AppError::BadRequest(format!("could not read request body: {err:?}")))?;

        let payload = match content_type.as_deref() {
            Some(content_type) if content_type.starts_with(JSON_CONTENT_TYPE) => {
                serde_json::from_slice(&bytes).map_err(|err| {
                    AppError::BadRequest(format!("request body is not valid JSON: {err}"))
                })?
            }
            _ => M::decode(bytes.as_ref()).map_err(|err| {
                AppError::BadRequest(format!(
                    "request body is not a valid protobuf message: {err}"
                ))
            })?,
        };

        Ok(Self(payload))
    }
}
