use axum::{
    body::Bytes,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use prost::Message;
use sea_orm::DbErr;

use crate::proto::ErrorResponse;

/// Content type used for every protobuf payload exchanged with the API.
pub const PROTO_CONTENT_TYPE: &str = "application/x-protobuf";

/// Application level error that is serialized back to the client as an
/// `ErrorResponse` protobuf body.
#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    NotFound(String),
    Database(DbErr),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::BadRequest(msg) => write!(f, "{msg}"),
            AppError::NotFound(msg) => write!(f, "{msg}"),
            AppError::Database(err) => write!(f, "database error: {err}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<DbErr> for AppError {
    fn from(err: DbErr) -> Self {
        AppError::Database(err)
    }
}

impl AppError {
    pub fn status(&self) -> StatusCode {
        match self {
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        if status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!(error = %self, "request failed");
        }
        protobuf_response(
            status,
            &ErrorResponse {
                message: self.to_string(),
            },
        )
    }
}

/// Serialize a protobuf message into an HTTP response.
pub fn protobuf_response<M: Message>(status: StatusCode, message: &M) -> Response {
    let mut buf = Vec::with_capacity(message.encoded_len());
    // Writing into a `Vec` never fails.
    message
        .encode(&mut buf)
        .expect("encoding into a Vec is infallible");

    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, PROTO_CONTENT_TYPE)
        .body(axum::body::Body::from(buf))
        .expect("valid response")
}

/// Parse an HTTP body as a protobuf message.
pub fn decode_body<M: Message + Default>(bytes: &Bytes) -> Result<M, AppError> {
    M::decode(bytes.as_ref()).map_err(|err| {
        AppError::BadRequest(format!(
            "request body is not a valid protobuf message: {err}"
        ))
    })
}
