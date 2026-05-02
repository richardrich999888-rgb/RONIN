use anyhow::{Result, Context};
use clap::{Parser, Subcommand};
use colored::*;
use stateweave_core::{State, OpLog, CheckpointManager, GossipNode, Operation, OperationPayload, Timestamp};
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use std::path::PathBuf;
use std::fs;

#[derive(Parser)]
#[command(name = "stateweave")]
#[command(about = "Unified execution fabric CLI", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new StateWeave node
    Init {
        #[arg(short, long, default_value = ".stateweave")]
        path: PathBuf,
    },
    /// Run the StateWeave node
    Run {
        #[arg(short, long, default_value = ".stateweave")]
        path: PathBuf,
        #[arg(short, long, default_value = "127.0.0.1:8000")]
        addr: String,
        #[arg(short, long)]
        peers: Vec<String>,
    },
    /// Inspect current state
    Inspect {
        #[arg(short, long, default_value = ".stateweave")]
        path: PathBuf,
    },
    /// Submit a test operation
    Submit {
        #[arg(short, long, default_value = ".stateweave")]
        path: PathBuf,
        #[arg(short, long)]
        key: String,
        #[arg(short, long)]
        val: i64,
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { path } => {
            println!("{} Initializing node at {:?}", "●".green(), path);
            if !path.exists() {
                fs::create_dir_all(&path)?;
            }
            
            // Generate keys
            let mut csprng = OsRng;
            let signing_key = SigningKey::generate(&mut csprng);
            fs::write(path.join("key.priv"), signing_key.to_bytes())?;
            println!("{} Identity generated successfully", "✔".green());
            Ok(())
        }
        Commands::Run { path, addr, peers } => {
            println!("{} Starting StateWeave node on {}", "🚀".blue(), addr);
            
            let log = OpLog::open(path.join("ops.db"))?;
            let node = GossipNode::new(&addr).await?;
            
            for peer in &peers {
                node.add_peer(peer.parse().context("Invalid peer address")?);
            }

            println!("{} Connected to {} peers", "✔".green(), peers.len());
            
            // Background sync loop (MVP stub)
            let node_handle = tokio::spawn(async move {
                let _ = node.listen().await;
            });

            node_handle.await?;
            Ok(())
        }
        Commands::Inspect { path } => {
            let log = OpLog::open(path.join("ops.db"))?;
            let ops = log.get_all()?;
            
            let mut state = State::new();
            for op in ops {
                state.apply_operation(&op);
            }

            println!("{}:", "Current State".bold().cyan());
            for (k, v) in state.data {
                println!("  {} => {:?}", k.yellow(), v);
            }
            Ok(())
        }
        Commands::Submit { path, key, val } => {
            let log = OpLog::open(path.join("ops.db"))?;
            let key_data = fs::read(path.join("key.priv")).context("Identity not found. Run 'init' first.")?;
            let mut key_bytes = [0u8; 32];
            key_bytes.copy_from_slice(&key_data);
            let signing_key = SigningKey::from_bytes(&key_bytes);

            let op = Operation::new(
                OperationPayload::Set { key, value: val },
                Timestamp::new(chrono::Utc::now().timestamp() as u64, chrono::Utc::now().timestamp()),
                &signing_key,
            ).map_err(|e| anyhow::anyhow!("Op creation failed: {:?}", e))?;

            log.append(&op)?;
            println!("{} Operation {} submitted locally", "✔".green(), hex::encode(&op.id[..4]));
            Ok(())
        }
    }
}
