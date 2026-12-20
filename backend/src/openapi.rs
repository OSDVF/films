//! OpenAPI document behind the API reference page.
//!
//! This module holds the document's metadata; the paths and schemas are
//! contributed by the `#[utoipa::path]` handlers in [`crate::api`] and by
//! the generated transport types (the `utoipa` attributes in `build.rs`).
//! The assembled document is rendered by Swagger UI at `/docs` and served
//! as raw JSON at `/api-docs/openapi.json`.

use utoipa::{
    OpenApi,
    openapi::{
        KnownFormat,
        schema::{ObjectBuilder, SchemaFormat, Type},
    },
};

/// Title and description of the OpenAPI document. The version comes from
/// `CARGO_PKG_VERSION` via utoipa's `CARGO_*` env merging.
#[derive(OpenApi)]
#[openapi(info(
    title = "films API",
    description = "Film watch records. Bodies follow the proto3 JSON mapping: \
        int64 fields are JSON strings, `date` is an RFC 3339 string, and \
        fields equal to their proto3 default (e.g. `rating` 0 or an empty \
        `description`) are omitted from JSON payloads. Responses are \
        protobuf (`application/x-protobuf`) by default and JSON when the \
        request sends `Accept: application/json`, which is what the examples \
        below use."
))]
pub struct ApiDoc;

/// The assembled OpenAPI document.
///
/// utoipa seeds `info` from the `CARGO_*` environment variables; Cargo sets
/// `CARGO_PKG_LICENSE` to an empty string for a crate without a `license`
/// field, which would render as a license with an empty name. Drop it here.
pub fn document() -> utoipa::openapi::OpenApi {
    let mut api = ApiDoc::openapi();
    api.info.license = None;
    api
}

/// The proto3 JSON shape of `google.protobuf.Timestamp`: an RFC 3339 string,
/// exactly what `pbjson` serializes the generated `date` fields as.
///
/// `build.rs` points the generated `date` fields here via
/// `#[schema(value_type = ...)]` because `pbjson_types::Timestamp` is a
/// foreign type and cannot receive a `ToSchema` impl (orphan rule).
pub struct Timestamp;

impl utoipa::PartialSchema for Timestamp {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::DateTime)))
            .into()
    }
}

impl utoipa::ToSchema for Timestamp {}
