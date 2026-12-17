fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")?;
    let proto_dir = format!("{manifest_dir}/../proto");
    let protos = format!("{proto_dir}/record.proto");

    println!("cargo::rerun-if-changed={protos}");
    println!("cargo::rerun-if-changed={proto_dir}");

    prost_build::Config::new().compile_protos(&[protos], &[proto_dir])?;

    Ok(())
}
