//! Hardcoded values shared across the backend.

// --- server -----------------------------------------------------------------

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
/// Upper bound accepted for `page`.
///
/// Pages are fetched with `LIMIT`/`OFFSET`, so an unbounded page number would
/// let a client request an arbitrarily expensive scan (and overflow the
/// `page_size * page` offset arithmetic inside the paginator).
pub const MAX_PAGE: u64 = 10_000;

// --- statistics -------------------------------------------------------------

/// Maximum width of the statistics month range, inclusive.
pub const MAX_STATISTICS_MONTHS: i64 = 12;

// --- record fields ----------------------------------------------------------

/// Upper bound for `Record.name`, in characters.
pub const MAX_NAME_LEN: usize = 200;
/// Upper bound for `Record.description`, in characters.
pub const MAX_DESCRIPTION_LEN: usize = 10_000;

// --- authentication ---------------------------------------------------------

/// Upper bound for the login part of an `Authorization: Basic` header.
pub const MAX_LOGIN_LEN: usize = 255;
/// Upper bound for the password part of an `Authorization: Basic` header.
pub const MAX_PASSWORD_LEN: usize = 1024;
