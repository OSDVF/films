fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")?;
    let out_dir = std::env::var("OUT_DIR")?;
    let proto_dir = format!("{manifest_dir}/../proto");
    let protos = format!("{proto_dir}/record.proto");
    let descriptor_path = format!("{out_dir}/films_descriptor.bin");

    println!("cargo::rerun-if-changed={protos}");
    println!("cargo::rerun-if-changed={proto_dir}");

    let mut config = prost_build::Config::new();
    config.file_descriptor_set_path(&descriptor_path);
    // Use pbjson-types' well-known types so the serde impls emitted below
    // match the prost types (both then point at `::pbjson_types::Timestamp`).
    config.extern_path(".google.protobuf.Timestamp", "::pbjson_types::Timestamp");
    config.compile_protos(&[protos], &[proto_dir])?;

    // JSON (de)serialization following the proto3 JSON mapping, so request
    // bodies can be sent as `application/json` as well as protobuf.
    pbjson_build::Builder::new()
        .register_descriptors(&std::fs::read(descriptor_path)?)?
        .build(&[".films"])?;

    Ok(())
}
