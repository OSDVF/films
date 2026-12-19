//! Hardcoded values shared across the backend.

// --- server -----------------------------------------------------------------

/// Default DSN; override with `DATABASE_URL`.
pub const DEFAULT_DATABASE_URL: &str = "postgres://films:films@localhost:5432/films";
/// Default listen address; override with `ADDR`.
pub const DEFAULT_ADDR: &str = "127.0.0.1:8080";

// --- transport --------------------------------------------------------------

/// Content type used for every protobuf payload exchanged with the API.
pub const PROTO_CONTENT_TYPE: &str = "application/x-protobuf";
/// Content type accepted for JSON request payloads.
pub const JSON_CONTENT_TYPE: &str = "application/json";

// --- pagination -------------------------------------------------------------

/// Records per page when the request does not specify `page_size`.
pub const DEFAULT_PAGE_SIZE: u64 = 20;
/// Upper bound accepted for `page_size`.
pub const MAX_PAGE_SIZE: u64 = 100;
