//! Shared types for the RCVA core engine.
//!
//! This crate intentionally contains only deterministic data structures.

use core::fmt;

pub type Commitment = [u8; 32];

/// Deterministic 32-byte autonomous identity node ID.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub [u8; 32]);

impl NodeId {
    /// Test helper for compact deterministic IDs.
    pub fn from_u64(x: u64) -> Self {
        let mut out = [0u8; 32];
        out[24..].copy_from_slice(&x.to_be_bytes());
        Self(out)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NodeId(0x")?;
        for b in &self.0[24..] {
            write!(f, "{b:02x}")?;
        }
        write!(f, ")")
    }
}

/// Issued node record in the derivation DAG.
///
/// Required minimal fields for RCVA Phase 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeRecord {
    pub node_id: NodeId,
    /// Canonically ordered parent IDs (lexicographic by bytes).
    pub parent_ids: Vec<NodeId>,
    /// Commitment over the full ancestor closure including self.
    pub ancestor_commitment: Commitment,
    /// Deterministic depth from root (root = 0).
    pub depth: u32,
    /// Node schema/version field.
    pub version: u32,
}

/// Immutable revocation snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevocationSnapshot {
    pub snapshot_id: [u8; 32],
    pub revocation_commitment: Commitment,
    /// Monotonic append-only index.
    pub monotonic_index: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationResult {
    Valid,
    CascadeRevoked { revoked_ancestor: NodeId },
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum RcvaError {
    #[error("parent list must not be empty for non-root node")]
    EmptyParents,
    #[error("parent IDs must be canonical and unique")]
    NonCanonicalParents,
    #[error("node already exists")]
    NodeAlreadyExists,
    #[error("parent not found: {0:?}")]
    ParentNotFound(NodeId),
    #[error("cycle detected")]
    CycleDetected,
    #[error("witness commitment mismatch")]
    CommitmentMismatch,
    #[error("ancestor closure must include self")]
    MissingSelfInClosure,
    #[error("ancestor closure ordering invalid")]
    NonCanonicalClosure,
    #[error("snapshot index must be monotonic")]
    NonMonotonicSnapshot,
    #[error("proof verification failed")]
    InvalidProof,
}
