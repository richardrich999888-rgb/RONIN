//! Node configuration and CLI parsing for aiqbft-node.

use clap::Parser;

/// A distributed AI-QBFT consensus node.
#[derive(Parser, Debug, Clone)]
#[command(name = "aiqbft-node", about = "AI-QBFT distributed consensus node")]
pub struct Cli {
    /// Node ID (0-indexed, must be unique in the cluster).
    #[arg(long)]
    pub id: u32,

    /// gRPC listen port for this node.
    #[arg(long, default_value_t = 50051)]
    pub port: u16,

    /// Comma-separated list of peer addresses (e.g. "127.0.0.1:50052,127.0.0.1:50053").
    #[arg(long, value_delimiter = ',')]
    pub peers: Vec<String>,

    /// Run this node in malicious mode (sends invalid signatures, drops messages).
    #[arg(long, default_value_t = false)]
    pub malicious: bool,

    /// Data directory for block persistence (uses in-memory if not specified).
    #[arg(long)]
    pub data_dir: Option<String>,

    /// Directory for key exchange files (default: /tmp/aiqbft-keys).
    #[arg(long)]
    pub keys_dir: Option<String>,
}

/// Parsed peer info: maps peer index to their gRPC endpoint.
#[derive(Debug, Clone)]
pub struct PeerEndpoint {
    pub peer_id: u32,
    pub endpoint: String,
}

impl Cli {
    /// Parse peer addresses into structured PeerEndpoints.
    /// Peer IDs are assigned sequentially, skipping this node's own ID.
    pub fn parse_peers(&self) -> Vec<PeerEndpoint> {
        let mut peer_id: u32 = 0;
        self.peers
            .iter()
            .map(|addr| {
                if peer_id == self.id {
                    peer_id += 1;
                }
                let endpoint = PeerEndpoint {
                    peer_id,
                    endpoint: format!("http://{}", addr),
                };
                peer_id += 1;
                endpoint
            })
            .collect()
    }
}
