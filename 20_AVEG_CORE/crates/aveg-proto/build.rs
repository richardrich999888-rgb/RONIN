fn main() -> Result<(), Box<dyn std::error::Error>> {
    prost_build::compile_protos(&["proto/impulse.proto"], &["proto/"])?;
    Ok(())
}
