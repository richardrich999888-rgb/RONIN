use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::net::UdpSocket;
use bloomfilter::Bloom;

use crate::algebra::merge::State;
use crate::algebra::operation::Operation;

/// Bloom filter configuration constants
const BLOOM_FP_RATE: f64 = 0.01;
const BLOOM_MIN_ITEMS: usize = 100;

#[derive(Debug, Serialize, Deserialize)]
pub enum Message {
    Gossip {
        bloom_filter: Vec<u8>,
        num_items: u64,
    },
    PullRequest {
        missing_ids: Vec<[u8; 32]>,
    },
    PushData {
        operations: Vec<Operation>,
    },
}

pub struct GossipNode {
    socket: Arc<UdpSocket>,
    peers: Arc<Mutex<HashSet<SocketAddr>>>,
    state: Arc<Mutex<State>>,
}

impl GossipNode {
    pub async fn new(addr: &str, state: Arc<Mutex<State>>) -> Result<Self> {
        let socket = UdpSocket::bind(addr).await?;
        Ok(Self {
            socket: Arc::new(socket),
            peers: Arc::new(Mutex::new(HashSet::new())),
            state,
        })
    }

    pub fn add_peer(&self, addr: SocketAddr) {
        self.peers.lock().unwrap().insert(addr);
    }

    pub async fn broadcast_gossip(&self, op_ids: &[[u8; 32]]) -> Result<()> {
        let mut bloom = Bloom::new_for_fp_rate(op_ids.len().max(BLOOM_MIN_ITEMS), BLOOM_FP_RATE);
        for id in op_ids {
            bloom.set(id);
        }

        let msg = Message::Gossip {
            bloom_filter: bloom.bitmap(),
            num_items: op_ids.len() as u64,
        };
        let data = serde_json::to_vec(&msg)?;

        let peers = self.peers.lock().unwrap().clone();
        for peer in peers {
            self.socket.send_to(&data, peer).await?;
        }

        Ok(())
    }

    /// Send a message to a specific peer
    async fn send_to(&self, msg: &Message, addr: SocketAddr) -> Result<()> {
        let data = serde_json::to_vec(msg)?;
        self.socket.send_to(&data, addr).await?;
        Ok(())
    }

    pub async fn listen(&self) -> Result<()> {
        let mut buf = vec![0u8; 65535];
        loop {
            let (len, addr) = self.socket.recv_from(&mut buf).await?;
            let msg: Message = match serde_json::from_slice(&buf[..len]) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("[Sync] Failed to deserialize message from {}: {}", addr, e);
                    continue;
                }
            };

            // Proactive peer discovery
            self.add_peer(addr);

            match msg {
                Message::Gossip {
                    bloom_filter,
                    num_items,
                } => {
                    // Compare remote bloom filter against local operations
                    // to find operations the remote node is missing
                    let state = self.state.lock().unwrap();
                    let local_ops = &state.operations;

                    // Reconstruct remote bloom filter from serialized bitmap
                    let bitmap_bits = bloom_filter.len() * 8;
                    let num_hashes = 7; // standard for 1% FP rate
                    let remote_bloom = Bloom::from_existing(
                        &bloom_filter,
                        bitmap_bits as u64,
                        num_hashes,
                        [
                            (0x517cc1b727220a95, 0x6969f18e21e6e3a4),
                            (0x0a149ceb5b3a693, 0x76b4a2d36cc3e29f),
                        ],
                    );

                    // Find local ops NOT in remote bloom (likely missing on remote)
                    let ops_to_send: Vec<Operation> = local_ops
                        .iter()
                        .filter(|op| !remote_bloom.check(&op.id))
                        .cloned()
                        .collect();
                    drop(state);

                    // Push missing operations directly
                    if !ops_to_send.is_empty() {
                        let push_msg = Message::PushData {
                            operations: ops_to_send,
                        };
                        if let Err(e) = self.send_to(&push_msg, addr).await {
                            eprintln!("[Sync] Failed to push ops to {}: {}", addr, e);
                        }
                    }
                }
                Message::PullRequest { missing_ids } => {
                    // Find requested operations from local state and send them
                    let id_set: HashSet<[u8; 32]> = missing_ids.into_iter().collect();
                    let state = self.state.lock().unwrap();
                    let requested_ops: Vec<Operation> = state
                        .operations
                        .iter()
                        .filter(|op| id_set.contains(&op.id))
                        .cloned()
                        .collect();
                    drop(state);

                    if !requested_ops.is_empty() {
                        let push_msg = Message::PushData {
                            operations: requested_ops,
                        };
                        if let Err(e) = self.send_to(&push_msg, addr).await {
                            eprintln!("[Sync] Failed to send pull response to {}: {}", addr, e);
                        }
                    }
                }
                Message::PushData { operations } => {
                    // Verify and apply received operations to local state
                    let mut state = self.state.lock().unwrap();
                    let mut applied = 0u32;
                    let mut rejected = 0u32;
                    for op in operations {
                        match op.verify() {
                            Ok(()) => {
                                state.apply_operation(&op);
                                applied += 1;
                            }
                            Err(e) => {
                                eprintln!(
                                    "[Sync] Rejected operation {:?} from {}: {}",
                                    hex::encode(op.id),
                                    addr,
                                    e
                                );
                                rejected += 1;
                            }
                        }
                    }
                    if applied > 0 || rejected > 0 {
                        println!(
                            "[Sync] Applied {} / rejected {} operations from {}",
                            applied, rejected, addr
                        );
                    }
                }
            }
        }
    }
}
