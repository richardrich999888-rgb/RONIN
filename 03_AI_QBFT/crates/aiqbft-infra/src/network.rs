//! In-memory network port implementation for AI-QBFT testing.
//!
//! Provides a channel-based message delivery system for deterministic
//! testing of consensus protocol behavior.

use aiqbft_core::ports::NetworkPort;
use aiqbft_types::consensus::ConsensusMessage;
use aiqbft_types::validator::ValidatorId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Message captured by the in-memory network.
#[derive(Clone, Debug)]
pub struct CapturedMessage {
    /// The target validator (None = broadcast)
    pub target: Option<ValidatorId>,
    /// The consensus message
    pub message: ConsensusMessage,
}

/// In-memory network for testing consensus message delivery.
///
/// Captures all sent/broadcast messages for test inspection.
/// Does NOT deliver messages automatically — tests must explicitly
/// drain and forward messages to simulate network behavior.
#[derive(Clone)]
pub struct InMemoryNetwork {
    messages: Arc<Mutex<Vec<CapturedMessage>>>,
}

impl InMemoryNetwork {
    pub fn new() -> Self {
        Self {
            messages: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Drain all captured messages.
    pub fn drain_messages(&self) -> Vec<CapturedMessage> {
        let mut msgs = self.messages.lock().unwrap();
        msgs.drain(..).collect()
    }

    /// Get number of pending messages.
    pub fn pending_count(&self) -> usize {
        self.messages.lock().unwrap().len()
    }

    /// Check if any messages have been sent.
    pub fn is_empty(&self) -> bool {
        self.messages.lock().unwrap().is_empty()
    }
}

impl Default for InMemoryNetwork {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkPort for InMemoryNetwork {
    fn broadcast(&self, message: ConsensusMessage) {
        let mut msgs = self.messages.lock().unwrap();
        msgs.push(CapturedMessage {
            target: None,
            message,
        });
    }

    fn send_to(&self, target: &ValidatorId, message: ConsensusMessage) {
        let mut msgs = self.messages.lock().unwrap();
        msgs.push(CapturedMessage {
            target: Some(target.clone()),
            message,
        });
    }
}

/// Multi-node network hub connecting multiple InMemoryNetwork instances.
///
/// Simulates a network where messages from one node are delivered to
/// all other nodes (for broadcast) or to a specific node (for send_to).
pub struct NetworkHub {
    nodes: HashMap<Vec<u8>, InMemoryNetwork>,
}

impl NetworkHub {
    /// Create a new hub with networks for the given validator IDs.
    pub fn new(validator_ids: &[ValidatorId]) -> Self {
        let mut nodes = HashMap::new();
        for vid in validator_ids {
            nodes.insert(vid.0.clone(), InMemoryNetwork::new());
        }
        Self { nodes }
    }

    /// Get the network adapter for a specific validator.
    pub fn network_for(&self, validator_id: &ValidatorId) -> Option<&InMemoryNetwork> {
        self.nodes.get(&validator_id.0)
    }

    /// Total messages across all nodes.
    pub fn total_messages(&self) -> usize {
        self.nodes.values().map(|n| n.pending_count()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiqbft_types::consensus::ConsensusMessage;

    fn make_vid(id: u8) -> ValidatorId {
        ValidatorId(vec![id; 32])
    }

    fn make_broadcast_msg() -> ConsensusMessage {
        // Use the simplest variant — Prepare
        ConsensusMessage::Prepare {
            height: 1,
            view: 0,
            block_hash: [0u8; 32],
            validator: make_vid(1),
            signature: aiqbft_types::crypto::DilithiumSignature(vec![0; 32]),
        }
    }

    #[test]
    fn test_broadcast_captures_message() {
        let net = InMemoryNetwork::new();
        assert!(net.is_empty());

        net.broadcast(make_broadcast_msg());
        assert_eq!(net.pending_count(), 1);

        let msgs = net.drain_messages();
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].target.is_none()); // broadcast
        assert!(net.is_empty());
    }

    #[test]
    fn test_send_to_captures_target() {
        let net = InMemoryNetwork::new();
        let target = make_vid(2);

        net.send_to(&target, make_broadcast_msg());
        let msgs = net.drain_messages();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].target, Some(target));
    }

    #[test]
    fn test_multiple_messages() {
        let net = InMemoryNetwork::new();
        net.broadcast(make_broadcast_msg());
        net.broadcast(make_broadcast_msg());
        net.send_to(&make_vid(3), make_broadcast_msg());

        assert_eq!(net.pending_count(), 3);
        let msgs = net.drain_messages();
        assert_eq!(msgs.len(), 3);
        assert!(net.is_empty());
    }

    #[test]
    fn test_network_hub() {
        let v1 = make_vid(1);
        let v2 = make_vid(2);
        let hub = NetworkHub::new(&[v1.clone(), v2.clone()]);

        let net1 = hub.network_for(&v1).unwrap();
        net1.broadcast(make_broadcast_msg());

        assert_eq!(hub.total_messages(), 1);
    }
}
