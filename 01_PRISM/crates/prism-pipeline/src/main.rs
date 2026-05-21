//! PRISM CLI — Command-line interface for content verification.
//!
//! Commands:
//! - `prism-cli verify <file>` — Full pipeline verification
//! - `prism-cli attest <file>` — Generate attestation only
//! - `prism-cli anomaly <file>` — Run anomaly detection only
//! - `prism-cli serve` — Start minimal API server

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process;

use prism_pipeline::anomaly;
use prism_pipeline::attestation;
use prism_pipeline::ingest;
use prism_pipeline::pipeline::{self, PipelineConfig};

#[derive(Parser)]
#[command(
    name = "prism-cli",
    about = "PRISM Content Verification Pipeline",
    version = "0.1.0",
    long_about = "End-to-end content verification with entropy analysis, \
                  cryptographic attestation, and multi-party quorum verification."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Verify a file through the full PRISM pipeline
    Verify {
        /// Path to the file to verify
        file: PathBuf,
        /// Number of validators for quorum (default: 4)
        #[arg(short = 'n', long, default_value = "4")]
        validators: usize,
    },
    /// Generate an attestation (CAPE CPC) for a file
    Attest {
        /// Path to the file to attest
        file: PathBuf,
    },
    /// Run anomaly detection (EACD) on a file
    Anomaly {
        /// Path to the file to analyze
        file: PathBuf,
    },
    /// Start the minimal API server
    Serve {
        /// Port to listen on
        #[arg(short, long, default_value = "8080")]
        port: u16,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Verify { file, validators } => cmd_verify(&file, validators),
        Commands::Attest { file } => cmd_attest(&file),
        Commands::Anomaly { file } => cmd_anomaly(&file),
        Commands::Serve { port } => cmd_serve(port),
    }
}

fn cmd_verify(path: &PathBuf, n_validators: usize) {
    eprintln!("🔍 PRISM: Verifying {}...\n", path.display());

    let config = PipelineConfig {
        n_validators,
    };

    match pipeline::verify_file(path, &config) {
        Ok(result) => {
            print!("{}", pipeline::format_result(&result));
            if !result.valid {
                process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("❌ Pipeline error: {}", e);
            process::exit(2);
        }
    }
}

fn cmd_attest(path: &PathBuf) {
    eprintln!("📝 PRISM: Generating attestation for {}...\n", path.display());

    let content = match ingest::ingest_file(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("❌ Ingest error: {}", e);
            process::exit(2);
            }
    };

    match attestation::create_attestation(&content) {
        Ok(att) => {
            println!("═══ PRISM Attestation ═══");
            println!("  Content Hash:    {}", hex_encode(&content.content_hash));
            println!("  Content Size:    {} bytes", content.size);
            println!("  Entropy Score:   {:.4} bits", att.entropy_score);
            println!("  Generator ID:    {}", hex_encode(att.generator_id.as_bytes()));
            println!("  PK Size:         {} bytes (Dilithium-3)", att.public_key_bytes.len());
            println!("  Signature:       {} bytes", att.certificate.signature.0.len());
            println!("  CPC Version:     {}", att.certificate.version);
            println!("  Modality:        {:?}", att.certificate.modality);
            println!("═════════════════════════");
        }
        Err(e) => {
            eprintln!("❌ Attestation error: {}", e);
            process::exit(2);
        }
    }
}

fn cmd_anomaly(path: &PathBuf) {
    eprintln!("🔬 PRISM: Running anomaly detection on {}...\n", path.display());

    let content = match ingest::ingest_file(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("❌ Ingest error: {}", e);
            process::exit(2);
        }
    };

    match anomaly::detect_anomaly(&content) {
        Ok(report) => {
            println!("═══ PRISM Anomaly Report ═══");
            println!("  Anomaly Score:   {:.4}", report.anomaly_score);
            println!("  Classification:  {:?}", report.classification);
            println!("  Confidence:      {:.4}", report.confidence);
            println!("  Global Entropy:  {:.4} bits", report.features.global);
            println!("  Spatial Entropy: {:.4} bits", report.features.spatial);
            println!("  Spectral:        {:.4} bits", report.features.spectral);
            println!("  Noise Residual:  {:.4} bits", report.features.noise_residual);
            if let Some(temporal) = report.features.temporal {
                println!("  Temporal:        {:.4} bits", temporal);
            }
            if report.flags.is_empty() {
                println!("  Flags:           (none)");
            } else {
                let flags: Vec<String> = report.flags.iter().map(|f| f.to_string()).collect();
                println!("  Flags:           {}", flags.join(", "));
            }
            println!("═════════════════════════════");
        }
        Err(e) => {
            eprintln!("❌ Anomaly detection error: {}", e);
            process::exit(2);
        }
    }
}

fn cmd_serve(port: u16) {
    eprintln!("🌐 PRISM API Server starting on port {}...", port);
    prism_pipeline::api::run_server(port);
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}
