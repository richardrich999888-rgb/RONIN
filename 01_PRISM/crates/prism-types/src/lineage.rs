//! Model lineage types for PRISM AMIS mechanism.
//!
//! The Model Lineage Tree is a Merkle tree where each leaf represents a
//! training/modification event in an AI model's history. Enables verifiable
//! provenance queries: "Was this model fine-tuned from base model X?"

use crate::crypto::Hash256;

/// Type of event in a model's lineage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineageEventType {
    /// Original base model (root of lineage tree)
    BaseModel,
    /// Derived from a parent model (general derivation)
    Derived,
    /// Fine-tuned from a parent model
    FineTuned,
    /// Merged from multiple parent models
    Merged,
    /// Quantized version of a parent model
    Quantized,
}

/// A single event in a model's lineage history.
///
/// Each event becomes a leaf in the Model Lineage Tree (Merkle tree).
/// Leaf hash = SHA3-256(event_type || parent_id_bytes || parent_lineage_root || timestamp || metadata_hash)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineageEvent {
    /// Type of lineage event
    pub event_type: LineageEventType,
    /// Entity ID of the parent model (EntityId::NONE for BaseModel)
    pub parent_id: Vec<u8>,
    /// Merkle root of the parent's lineage tree ([0u8; 32] for BaseModel)
    pub parent_lineage_root: Hash256,
    /// Timestamp of this event (milliseconds since epoch)
    pub timestamp: u64,
    /// SHA3-256 hash of event metadata (capabilities, dataset hash, hyperparams)
    pub metadata_hash: Hash256,
}

impl LineageEvent {
    /// Serializes the event to canonical bytes for Merkle leaf hashing.
    ///
    /// Format: event_type_byte || parent_id_len (u32 BE) || parent_id_bytes
    ///         || parent_lineage_root (32 bytes) || timestamp (u64 BE)
    ///         || metadata_hash (32 bytes)
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Event type as single byte
        buf.push(match self.event_type {
            LineageEventType::BaseModel => 0x00,
            LineageEventType::Derived => 0x01,
            LineageEventType::FineTuned => 0x02,
            LineageEventType::Merged => 0x03,
            LineageEventType::Quantized => 0x04,
        });

        // Parent ID with length prefix
        buf.extend_from_slice(&(self.parent_id.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.parent_id);

        // Parent lineage root
        buf.extend_from_slice(&self.parent_lineage_root);

        // Timestamp
        buf.extend_from_slice(&self.timestamp.to_be_bytes());

        // Metadata hash
        buf.extend_from_slice(&self.metadata_hash);

        buf
    }
}

/// Model Lineage Tree — Merkle tree of training/modification events.
///
/// Each leaf is a `LineageEvent`. The root commits to the entire training history.
/// Merkle proofs enable efficient verification of specific lineage claims.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelLineageTree {
    /// Merkle root of the lineage tree
    pub root: Hash256,
    /// Ordered list of lineage events (leaves)
    pub leaves: Vec<LineageEvent>,
}

/// Merkle inclusion proof for a specific leaf in a tree.
///
/// Used to prove a specific lineage event is part of a model's history
/// without revealing the entire history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerkleProof {
    /// Index of the leaf being proved
    pub leaf_index: usize,
    /// Sibling hashes along the path from leaf to root
    pub siblings: Vec<Hash256>,
    /// Direction flags: true = sibling is on the right, false = on the left
    pub path_directions: Vec<bool>,
    /// The Merkle root this proof validates against
    pub root: Hash256,
}
