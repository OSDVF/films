use super::*;

/// The spec must document every route and mirror the JSON field names and
/// types that `pbjson` actually emits (proto3 JSON mapping).
#[test]
fn openapi_documents_record_api() {
    let (_, api) = router_and_spec();
    let spec = serde_json::to_value(api).expect("OpenApi serializes to JSON");

    // All six operations are documented.
    let paths = &spec["paths"];
    for (path, method) in [
        ("/record", "get"),
        ("/record", "post"),
        ("/record/{id}", "get"),
        ("/record/{id}", "put"),
        ("/record/{id}", "patch"),
        ("/record/{id}", "delete"),
        ("/statistics", "get"),
        ("/auth/login", "post"),
        ("/auth/logout", "post"),
    ] {
        assert!(
            paths[path][method].is_object(),
            "missing {method} {path} in the spec"
        );
    }

    let schemas = &spec["components"]["schemas"];

    // proto3 JSON mapping: `page_size` travels as `pageSize` ...
    assert!(
        schemas["ListRecordsResponse"]["properties"]["pageSize"].is_object(),
        "ListRecordsResponse must expose `pageSize`"
    );
    // ... and int64 fields are JSON strings.
    assert_eq!(schemas["Record"]["properties"]["id"]["type"], "string");
    assert_eq!(
        schemas["ListRecordsResponse"]["properties"]["total"]["type"],
        "string"
    );

    // `date` is an RFC 3339 string, inline or via the shared `Timestamp`
    // schema that `build.rs` points the prost `date` fields at.
    let date = &schemas["Record"]["properties"]["date"];
    let date = if date["$ref"].is_string() {
        &schemas["Timestamp"]
    } else {
        date
    };
    assert_eq!(date["type"], "string");
    assert_eq!(date["format"], "date-time");

    // The server assigns `id`, so clients need not send it; proto3 omits
    // default-valued fields (`rating` 0, empty `description`), so only
    // `name`, `date` and `version` are genuinely required on the wire.
    let required = schemas["Record"]["required"]
        .as_array()
        .expect("Record.required");
    let required: Vec<_> = required.iter().filter_map(|value| value.as_str()).collect();
    assert_eq!(required, ["name", "date", "version"], "Record.required");

    let minified_required = schemas["RecordMinified"]["required"]
        .as_array()
        .expect("RecordMinified.required");
    let minified_required: Vec<_> = minified_required
        .iter()
        .filter_map(|value| value.as_str())
        .collect();
    assert_eq!(
        minified_required,
        ["name", "date", "version"],
        "RecordMinified.required"
    );

    // An empty page omits `records` and (with no rows at all) `total`,
    // but `page`/`pageSize` are always >= 1.
    let list_required = schemas["ListRecordsResponse"]["required"]
        .as_array()
        .expect("ListRecordsResponse.required");
    let list_required: Vec<_> = list_required
        .iter()
        .filter_map(|value| value.as_str())
        .collect();
    assert_eq!(
        list_required,
        ["page", "pageSize"],
        "ListRecordsResponse.required"
    );

    // A patch may set any subset of fields.
    let patch_required = schemas["RecordPatch"]
        .get("required")
        .and_then(|required| required.as_array())
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    assert!(
        patch_required.is_empty(),
        "RecordPatch must not require any field"
    );

    // Swagger UI shows the range next to the field; the text comes from
    // the rating comment in record.proto.
    assert_eq!(
        schemas["Record"]["properties"]["rating"]["description"],
        "Rating from 0 to the configured maximum (`MAX_RATING`, default 5)."
    );
}
