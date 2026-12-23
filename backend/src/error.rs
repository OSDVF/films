use axum::{
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use sea_orm::DbErr;

use crate::format::api_response;
use crate::proto::ErrorResponse;

/// Application level error that is serialized back to the client as an
/// `ErrorResponse` protobuf body.
#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized,
    InvalidCredentials,
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    UnsupportedMediaType(String),
    TooManyRequests { retry_after_secs: u64 },
    Internal(String),
    Database(DbErr),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::BadRequest(msg) => write!(f, "{msg}"),
            AppError::Unauthorized => write!(f, "authentication required"),
            AppError::InvalidCredentials => write!(f, "invalid login or password"),
            AppError::Forbidden(msg) => write!(f, "{msg}"),
            AppError::NotFound(msg) => write!(f, "{msg}"),
            AppError::Conflict(msg) => write!(f, "{msg}"),
            AppError::UnsupportedMediaType(msg) => write!(f, "{msg}"),
            AppError::TooManyRequests {
                retry_after_secs, ..
            } => write!(
                f,
                "too many requests, retry after {retry_after_secs} seconds"
            ),
            AppError::Internal(msg) => write!(f, "internal error: {msg}"),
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
            AppError::Unauthorized | AppError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AppError::Forbidden(_) => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::UnsupportedMediaType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            AppError::TooManyRequests { .. } => StatusCode::TOO_MANY_REQUESTS,
            AppError::Internal(_) | AppError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        let is_internal_error = matches!(&self, AppError::Database(_) | AppError::Internal(_));

        // Internal failures are logged in full server-side but never sent to
        // the client: database errors can carry SQL fragments, constraint and
        // column names, and row values.
        let message = if is_internal_error {
            tracing::error!(error = %self, "request failed");
            "internal server error".to_owned()
        } else {
            self.to_string()
        };

        let mut response = api_response(status, ErrorResponse { message });

        // Deliberately no `WWW-Authenticate: Basic` challenge on 401: it makes
        // browsers pop their native credentials dialog (even for fetch() and
        // failed logins) instead of letting the SPA redirect to /login.
        if let AppError::TooManyRequests {
            retry_after_secs, ..
        } = &self
            && let Ok(value) = HeaderValue::from_str(&retry_after_secs.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, value);
        }

        response
    }
}
