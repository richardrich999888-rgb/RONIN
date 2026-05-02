//! AI-QBFT Distributed Consensus Node
//!
//! Entry point for the `aiqbft-node` binary. Bootstraps the full consensus
//! infrastructure: Dilithium-3 keypair, gRPC server, network connections,
//! and the consensus event loop.
//!
//! ## Key Bootstrap Protocol
//!
//! Since all nodes need to know each other's public keys for signature
//! verification, we use a file-based key exchange:
//!
//! 1. Each node generates a Dilithium-3 keypair
//! 2. Each node writes its public key to `<keys-dir>/node_<id>.key`
//! 3. Each node waits for all peer key files to appear
//! 4. All nodes build the same ValidatorSet from the key files
//!
//! ## Usage
//!
//! ```bash
//! aiqbft-node --id 0 --port 50051 --peers "127.0.0.1:50052,127.0.0.1:50053,127.0.0.1:50054" --keys-dir /tmp/aiqbft-keys
//! ```

mod config;
mod runtime;

use aiqbft_crypto::RealCrypto;
use aiqbft_crypto::dilithium::DilithiumKeypair;
use aiqbft_network::server::GrpcServerHandler;
use aiqbft_network::GrpcNetwork;
use aiqbft_network::grpc::consensus_server::ConsensusServer;
use aiqbft_storage::InMemoryStore;
use aiqbft_types::crypto::DilithiumPublicKey;
use aiqbft_types::validator::{ValidatorId, ValidatorInfo, ValidatorSet};
use aiqbft_core::ports::CryptoPort;

use clap::Parser;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;
use tonic::transport::Server;

/// Derive a ValidatorId from a Dilithium public key (SHA-256 of the key bytes).
fn validator_id_from_pk(pk: &DilithiumPublicKey) -> ValidatorId {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(&pk.0);
    ValidatorId(hash[..32].to_vec())
}

/// Write this node's public key to the keys directory.
fn write_key_file(keys_dir: &PathBuf, node_id: u32, pk: &DilithiumPublicKey) {
    std::fs::create_dir_all(keys_dir).expect("Failed to create keys directory");
    let path = keys_dir.join(format!("node_{}.key", node_id));
    std::fs::write(&path, &pk.0).expect("Failed to write key file");
    tracing::info!("Wrote public key to {:?} ({} bytes)", path, pk.0.len());
}

/// Read a node's public key from the keys directory.
fn read_key_file(keys_dir: &PathBuf, node_id: u32) -> Option<DilithiumPublicKey> {
    let path = keys_dir.join(format!("node_{}.key", node_id));
    match std::fs::read(&path) {
        Ok(bytes) => Some(DilithiumPublicKey(bytes)),
        Err(_) => None,
    }
}

/// Wait for all peer key files to appear (with timeout).
async fn wait_for_all_keys(
    keys_dir: &PathBuf,
    total_nodes: u32,
    timeout_secs: u64,
) -> Vec<(u32, DilithiumPublicKey)> {
    let start = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(timeout_secs);

    loop {
        let mut keys = Vec::new();
        let mut all_found = true;

        for i in 0..total_nodes {
            match read_key_file(keys_dir, i) {
                Some(pk) => keys.push((i, pk)),
                None => {
                    all_found = false;
                    break;
                }
            }
        }

        if all_found {
            tracing::info!("All {} key files found", total_nodes);
            return keys;
        }

        if start.elapsed() > timeout {
            panic!(
                "Timeout waiting for key files. Found {}/{} keys in {:?}",
                keys.len(),
                total_nodes,
                keys_dir
            );
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize structured logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let cli = config::Cli::parse();
    tracing::info!("Starting AI-QBFT node {}", cli.id);
    tracing::info!("Listening on port {}", cli.port);
    tracing::info!("Peers: {:?}", cli.peers);
    if cli.malicious {
        tracing::warn!("⚠️  MALICIOUS MODE ENABLED — this node will send invalid signatures");
    }

    let total_nodes = (cli.peers.len() + 1) as u32;
    let keys_dir = PathBuf::from(cli.keys_dir.clone().unwrap_or_else(|| "/tmp/aiqbft-keys".to_string()));

    // 1. Generate Dilithium-3 keypair
    let keypair = DilithiumKeypair::generate();
    let crypto = Arc::new(RealCrypto::from_keypair(keypair));
    let local_id = crypto.local_validator_id();
    let local_pk = crypto.local_public_key();
    tracing::info!(
        "Node {} identity: {:02x}{:02x}{:02x}{:02x}...",
        cli.id,
        local_id.0[0], local_id.0[1], local_id.0[2], local_id.0[3],
    );

    // 2. Write our public key to the keys directory
    write_key_file(&keys_dir, cli.id, &local_pk);

    // 3. Start gRPC server BEFORE key exchange (so peers can connect)
    let (message_tx, message_rx) = mpsc::channel(1024);
    let grpc_handler = GrpcServerHandler::new(message_tx);
    let addr = format!("0.0.0.0:{}", cli.port).parse()?;
    tracing::info!("gRPC server listening on {}", addr);

    let server_handle = tokio::spawn(async move {
        Server::builder()
            .add_service(ConsensusServer::new(grpc_handler))
            .serve(addr)
            .await
            .expect("gRPC server failed");
    });

    // 4. Wait for all peer key files (key bootstrap)
    tracing::info!("Waiting for all {} node key files in {:?}...", total_nodes, keys_dir);
    let all_keys = wait_for_all_keys(&keys_dir, total_nodes, 30).await;

    // 5. Build the validator set from real public keys
    let mut validators: Vec<ValidatorInfo> = Vec::with_capacity(total_nodes as usize);
    for (node_id, pk) in &all_keys {
        let vid = validator_id_from_pk(pk);
        tracing::info!(
            "Committee member {}: {:02x}{:02x}{:02x}{:02x}...",
            node_id,
            vid.0[0], vid.0[1], vid.0[2], vid.0[3],
        );
        validators.push(ValidatorInfo {
            id: vid,
            dilithium_pk: pk.clone(),
        });
    }
    let committee = ValidatorSet::new(validators);
    tracing::info!(
        "Committee: {} validators, quorum: {}, max Byzantine: {}",
        committee.len(), committee.quorum_size(), committee.max_byzantine()
    );

    // 6. Set up network and register peers with their REAL validator IDs
    let network = Arc::new(GrpcNetwork::new(local_id.clone()));

    let peer_endpoints = cli.parse_peers();
    for peer in &peer_endpoints {
        // Use the real validator ID from the key file
        let peer_pk = &all_keys[peer.peer_id as usize].1;
        let peer_vid = validator_id_from_pk(peer_pk);
        network.add_peer(peer_vid.clone(), peer.endpoint.clone()).await;
        tracing::info!(
            "Registered peer {} ({:02x}{:02x}...) at {}",
            peer.peer_id,
            peer_vid.0[0], peer_vid.0[1],
            peer.endpoint
        );
    }

    // 7. Set up storage
    let store = Arc::new(InMemoryStore::new());

    // 8. Run the consensus event loop
    let runtime_config = runtime::RuntimeConfig {
        node_id: cli.id,
        malicious: cli.malicious,
        timeout_ms: 10_000, // 10 second timeout
    };

    tracing::info!("Node {} entering consensus loop...", cli.id);
    runtime::run(message_rx, crypto, network, store, committee, runtime_config).await;

    tracing::info!("Node {} consensus complete, shutting down", cli.id);
    server_handle.abort();

    Ok(())
}
