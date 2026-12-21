fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")?;
    let out_dir = std::env::var("OUT_DIR")?;
    let proto_dir = format!("{manifest_dir}/../proto");
    // Every .proto in proto/ is part of the schema; new files are picked up
    // automatically (the vendored google/protobuf files live in a subfolder).
    let mut protos: Vec<_> = std::fs::read_dir(&proto_dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "proto"))
        .collect();
    protos.sort();
    if protos.is_empty() {
        return Err(format!("no .proto files found in {proto_dir}").into());
    }
    let descriptor_path = format!("{out_dir}/films_descriptor.bin");

    for proto in &protos {
        println!("cargo::rerun-if-changed={}", proto.display());
    }
    println!("cargo::rerun-if-changed={proto_dir}");

    let mut config = prost_build::Config::new();
    config.file_descriptor_set_path(&descriptor_path);
    // Use pbjson-types' well-known types so the serde impls emitted below
    // match the prost types (both then point at `::pbjson_types::Timestamp`).
    config.extern_path(".google.protobuf.Timestamp", "::pbjson_types::Timestamp");

    // OpenAPI (utoipa) schemas for the generated transport types; they are
    // rendered by Swagger UI at `/docs` (see `src/openapi.rs`).
    //
    // Insertion order matters: the derive must be added before any
    // `#[schema(...)]` helper attribute, otherwise rustc's
    // `legacy_derive_helpers` lint fires (and `clippy -D warnings` fails).
    //
    // The JSON shapes mirror the proto3 JSON mapping that pbjson
    // implements: keys are lowerCamelCase and int64 values travel as JSON
    // strings.
    config.type_attribute(".", "#[derive(utoipa::ToSchema)]");
    config.type_attribute(".", "#[schema(rename_all = \"camelCase\")]");
    config.type_attribute(
        ".films.Record",
        "#[schema(description = \"A single film watch record.\")]",
    );
    config.type_attribute(
        ".films.RecordMinified",
        "#[schema(description = \"Compact projection of Record used by the list endpoint; omits description to keep list responses small.\")]",
    );
    config.type_attribute(
        ".films.RecordPatch",
        "#[schema(description = \"Partial update payload for PATCH /record/{id}; only the fields that are set get applied.\")]",
    );
    config.type_attribute(
        ".films.ListRecordsResponse",
        "#[schema(description = \"One page of records plus pagination metadata.\")]",
    );
    config.type_attribute(
        ".films.DeleteRecordResponse",
        "#[schema(description = \"Confirms that a record was deleted.\")]",
    );
    config.type_attribute(
        ".films.ErrorResponse",
        "#[schema(description = \"Payload of every non-2xx response.\")]",
    );
    // int64 -> JSON string. proto3 omits fields equal to their default value,
    // so `rating` (0 is a valid rating), `description` (""), `records` (an
    // empty page) and `total` (no records at all) may legitimately be absent
    // from a JSON payload -- none of them may be required. `page` and
    // `page_size` are always >= 1, so they stay required.
    config.field_attribute("id", "#[schema(value_type = String, required = false)]");
    config.field_attribute("total", "#[schema(value_type = String, required = false)]");
    config.field_attribute("page", "#[schema(value_type = String)]");
    config.field_attribute("page_size", "#[schema(value_type = String)]");
    config.field_attribute("description", "#[schema(required = false)]");
    config.field_attribute("records", "#[schema(required = false)]");
    // `rating` is a non-optional proto3 scalar in the two response messages,
    // which utoipa would otherwise mark required. (The 0..=5 range comes from
    // the `// Rating from 0 to 5.` comment in record.proto, which prost turns
    // into a field doc comment that utoipa renders as the description.)
    config.field_attribute(".films.Record.rating", "#[schema(required = false)]");
    config.field_attribute(
        ".films.RecordMinified.rating",
        "#[schema(required = false)]",
    );
    // `google.protobuf.Timestamp` is compiled to `pbjson_types::Timestamp`,
    // a foreign type that cannot get a `ToSchema` impl (orphan rule); point
    // the schema at the RFC 3339 string it serializes to instead.
    config.field_attribute(
        ".films.Record.date",
        "#[schema(value_type = crate::openapi::Timestamp)]",
    );
    config.field_attribute(
        ".films.RecordMinified.date",
        "#[schema(value_type = crate::openapi::Timestamp)]",
    );
    // A patch may set any subset of fields, so `date` stays optional here
    // even though `value_type` would otherwise make it required.
    config.field_attribute(
        ".films.RecordPatch.date",
        "#[schema(value_type = crate::openapi::Timestamp, required = false)]",
    );

    config.compile_protos(&protos, &[proto_dir])?;

    // JSON (de)serialization following the proto3 JSON mapping, so request
    // bodies can be sent as `application/json` as well as protobuf.
    pbjson_build::Builder::new()
        .register_descriptors(&std::fs::read(descriptor_path)?)?
        .build(&[".films"])?;

    Ok(())
}
