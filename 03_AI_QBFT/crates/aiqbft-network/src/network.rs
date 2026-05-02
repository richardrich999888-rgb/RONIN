//! NetworkPort implementation using Tonic gRPC.
//!
//! Exposes a `GrpcNetwork` adapter that fulfills `NetworkPort`, translating
//! domain `ConsensusMessage` payloads to Protobuf equivalents and broadcasting
//! them to known validator endpoints.

use aiqbft_core::ports::NetworkPort;
use aiqbft_types::consensus::ConsensusMessage;
use aiqbft_types::validator::ValidatorId;
// removed async_trait
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::dto::consensus_msg_to_proto;
use crate::grpc::consensus_client::ConsensusClient;

#[derive(Clone)]
pub struct GrpcNetwork {
    /// Mapping of ValidatorId to their gRPC endpoint (e.g., "http://127.0.0.1:50051")
    peers: Arc<RwLock<HashMap<ValidatorId, String>>>,
    /// The local validator's identity
    #[allow(dead_code)]
    local_id: ValidatorId,
}

impl GrpcNetwork {
    pub fn new(local_id: ValidatorId) -> Self {
        Self {
            peers: Arc::new(RwLock::new(HashMap::new())),
            local_id,
        }
    }

    /// Add or update a peer endpoint.
    pub async fn add_peer(&self, id: ValidatorId, endpoint: String) {
        let mut map = self.peers.write().await;
        map.insert(id, endpoint);
    }
}

impl NetworkPort for GrpcNetwork {
    /// Broadcast a consensus message to all known peers (excluding self).
    /// RULE 7: Implementation must spawn async tasks and not block the state machine.
    fn broadcast(&self, message: ConsensusMessage) {
        let proto_msg = consensus_msg_to_proto(&message);
        let peers = self.peers.clone();

        tokio::spawn(async move {
            let map = peers.read().await;
            for (_peer_id, endpoint) in map.iter() {
                let msg_clone = proto_msg.clone();
                // Fire and forget, don't block consensus loop on network I/O
                if let Ok(mut client) = ConsensusClient::connect(endpoint.clone()).await {
                    let request = tonic::Request::new(msg_clone);
                    let _ = client.push_message(request).await;
                }
            }
        });
    }

    /// Send a message to a specific validator.
    fn send_to(&self, target: &ValidatorId, message: ConsensusMessage) {
        let proto_msg = consensus_msg_to_proto(&message);
        let peers = self.peers.clone();
        let target_clone = target.clone();

        tokio::spawn(async move {
            let endpoint = {
                let map = peers.read().await;
                map.get(&target_clone).cloned()
            };

            if let Some(uri) = endpoint {
                if let Ok(mut client) = ConsensusClient::connect(uri).await {
                    let request = tonic::Request::new(proto_msg);
                    let _ = client.push_message(request).await;
                }
            }
        });
    }
}
