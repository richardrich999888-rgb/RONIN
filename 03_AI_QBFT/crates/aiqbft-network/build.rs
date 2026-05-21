fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Compile proto files into Rust code
    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        // Ensure generated types derive necessary traits
        .type_attribute(".", "#[derive(serde::Serialize, serde::Deserialize)]")
        .compile(
            &[
                "../../proto/consensus.proto",
                "../../proto/vaic.proto",
                "../../proto/ai_service.proto",
            ],
            &["../../proto"], // Include path
        )?;

    Ok(())
}
