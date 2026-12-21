//! Code generation for the protobuf transport types.
//!
//! Every `.proto` in `proto/` is compiled with `protox` (pure Rust, bundles
//! the well-known types), then handed to `prost-build` for the Rust types and
//! `pbjson-build` for the proto3-JSON serde impls. OpenAPI schema attributes
//! are declared as data in the tables below.

use prost::Message;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")?;
    let proto_dir = format!("{manifest_dir}/../proto");

    // Every .proto in proto/ is part of the schema; new files are picked up
    // automatically. Well-known types (google/protobuf/*) come from protox,
    // so nothing has to be vendored in the repo.
    let mut protos: Vec<_> = std::fs::read_dir(&proto_dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "proto"))
        .collect();
    protos.sort();
    if protos.is_empty() {
        return Err(format!("no .proto files found in {proto_dir}").into());
    }
    for proto in &protos {
        println!("cargo::rerun-if-changed={}", proto.display());
    }
    println!("cargo::rerun-if-changed={proto_dir}");

    let descriptors = protox::compile(&protos, [&proto_dir])?;
    // Kept in memory for pbjson-build below; no descriptor file round-trip.
    let descriptor_bytes = descriptors.encode_to_vec();

    let mut config = prost_build::Config::new();
    // Use pbjson-types' well-known types so the serde impls match the prost
    // types (both then point at `::pbjson_types::Timestamp`).
    config.extern_path(".google.protobuf.Timestamp", "::pbjson_types::Timestamp");
    apply_openapi_attributes(&mut config);
    config.compile_fds(descriptors)?;

    // JSON (de)serialization following the proto3 JSON mapping, so request
    // bodies can be sent as `application/json` as well as protobuf.
    pbjson_build::Builder::new()
        .register_descriptors(&descriptor_bytes)?
        .build(&[".films"])?;

    Ok(())
}

/// Apply the OpenAPI (utoipa) schema attributes to the generated types.
fn apply_openapi_attributes(config: &mut prost_build::Config) {
    for &(proto_path, attribute) in TYPE_ATTRIBUTES {
        config.type_attribute(proto_path, attribute);
    }
    for &(proto_path, attribute) in FIELD_ATTRIBUTES {
        config.field_attribute(proto_path, attribute);
    }
}

/// `(proto path, Rust attribute)` applied to generated **types**.
///
/// Order matters: the `ToSchema` derive must precede any `#[schema(...)]`
/// helper attribute, otherwise rustc's `legacy_derive_helpers` lint fires
/// (and `clippy -D warnings` fails). Entries are applied in this order.
///
/// The JSON shapes mirror the proto3 JSON mapping that pbjson implements:
/// keys are lowerCamelCase and int64 values travel as JSON strings.
const TYPE_ATTRIBUTES: &[(&str, &str)] = &[
    // Every transport type is part of the OpenAPI document.
    (".", "#[derive(utoipa::ToSchema)]"),
    (".", "#[schema(rename_all = \"camelCase\")]"),
    (
        ".films.Record",
        "#[schema(description = \"A single film watch record.\")]",
    ),
    (
        ".films.RecordMinified",
        "#[schema(description = \"Compact projection of Record used by the list endpoint; omits description to keep list responses small.\")]",
    ),
    (
        ".films.RecordPatch",
        "#[schema(description = \"Partial update payload for PATCH /record/{id}; only the fields that are set get applied.\")]",
    ),
    (
        ".films.ListRecordsResponse",
        "#[schema(description = \"One page of records plus pagination metadata.\")]",
    ),
    (
        ".films.DeleteRecordResponse",
        "#[schema(description = \"Confirms that a record was deleted.\")]",
    ),
    (
        ".films.ErrorResponse",
        "#[schema(description = \"Payload of every non-2xx response.\")]",
    ),
    (
        ".films.LoginRequest",
        "#[schema(description = \"Credentials for POST /auth/login.\")]",
    ),
    (
        ".films.LoginResponse",
        "#[schema(description = \"JWT issued by POST /auth/login; also set as an HttpOnly cookie.\")]",
    ),
];

/// `(proto path, Rust attribute)` applied to generated **fields**.
///
/// proto3 omits fields equal to their default value, so `rating` (0 is a
/// valid rating), `description` (""), `records` (an empty page) and `total`
/// (no records at all) may legitimately be absent from a JSON payload -- none
/// of them may be required. `page` and `page_size` are always >= 1, so they
/// stay required.
const FIELD_ATTRIBUTES: &[(&str, &str)] = &[
    // int64 -> JSON string.
    ("id", "#[schema(value_type = String, required = false)]"),
    ("total", "#[schema(value_type = String, required = false)]"),
    ("page", "#[schema(value_type = String)]"),
    ("page_size", "#[schema(value_type = String)]"),
    ("description", "#[schema(required = false)]"),
    ("records", "#[schema(required = false)]"),
    // `rating` is a non-optional proto3 scalar in the response messages,
    // which utoipa would otherwise mark required. The 0..=5 range comes from
    // the `// Rating from 0 to 5.` comment in record.proto, rendered as the
    // field description.
    (".films.Record.rating", "#[schema(required = false)]"),
    (
        ".films.RecordMinified.rating",
        "#[schema(required = false)]",
    ),
    // `google.protobuf.Timestamp` is a foreign type that cannot get a
    // `ToSchema` impl (orphan rule); point at the RFC 3339 string it
    // serializes to instead. A patch may set any subset of fields, so `date`
    // stays optional there.
    (
        ".films.Record.date",
        "#[schema(value_type = crate::openapi::Timestamp)]",
    ),
    (
        ".films.RecordMinified.date",
        "#[schema(value_type = crate::openapi::Timestamp)]",
    ),
    (
        ".films.RecordPatch.date",
        "#[schema(value_type = crate::openapi::Timestamp, required = false)]",
    ),
];
