//! CMDAG node types and construction.
//!
//! Each node in the Cognitive Merkle DAG represents a verified computation
//! step. Nodes are content-addressed: their ID is derived from their type,
//! payload commitment, and verification level.
//!
//! ## Node Types (Section 9.1)
//!
//! - **Input**: Raw data entering the computation (e.g., user prompt, model weights).
//! - **Computation**: A processing step (e.g., attention layer, MLP forward pass).
//! - **Output**: Final results leaving the computation.
//! - **Aggregation**: Combines multiple inputs or intermediate results.

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;
use vcp_types::identifiers::CDAGNodeId;
use vcp_types::verification_level::VerificationLevel;

/// Type of a node in the Cognitive Merkle DAG.
///
/// Determines the node's role in the computation graph and its
/// verification requirements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CDAGNodeType {
    /// Raw data entering the computation.
    Input,
    /// A processing/transformation step.
    Computation,
    /// Final output leaving the computation.
    Output,
    /// Aggregation of multiple data streams.
    Aggregation,
}

impl CDAGNodeType {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Input => 0,
            Self::Computation => 1,
            Self::Output => 2,
            Self::Aggregation => 3,
        }
    }

    /// Creates a node type from its wire code.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` if the code is not recognized.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0 => Ok(Self::Input),
            1 => Ok(Self::Computation),
            2 => Ok(Self::Output),
            3 => Ok(Self::Aggregation),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "cdag_node_type",
                value: code.to_string(),
                min: "0".to_string(),
                max: "3".to_string(),
            }),
        }
    }

    /// Returns a human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Computation => "Computation",
            Self::Output => "Output",
            Self::Aggregation => "Aggregation",
        }
    }
}

/// A node in the Cognitive Merkle DAG.
///
/// Content-addressed: the `node_id` is computed from `(node_type, payload_commitment,
/// verification_level)`. Two nodes with identical content will have the same ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CDAGNode {
    /// Content-derived node identifier.
    node_id: CDAGNodeId,
    /// The type of this node.
    node_type: CDAGNodeType,
    /// The achieved verification level for this node's computation.
    verification_level: VerificationLevel,
    /// SHA-256 commitment to the node's payload (data, model state, etc.).
    payload_commitment: [u8; 32],
    /// Optional human-readable label for debugging/audit.
    label: Option<String>,
}

impl CDAGNode {
    /// Creates a new CMDAG node.
    ///
    /// The `node_id` is computed automatically from the content.
    ///
    /// # Arguments
    ///
    /// * `node_type` — The type of computation this node represents.
    /// * `verification_level` — The achieved verification level.
    /// * `payload_commitment` — SHA-256 commitment to the node's data.
    /// * `label` — Optional human-readable label.
    pub fn new(
        node_type: CDAGNodeType,
        verification_level: VerificationLevel,
        payload_commitment: [u8; 32],
        label: Option<String>,
    ) -> Self {
        let node_id = compute_node_id(node_type, verification_level, &payload_commitment);

        Self {
            node_id,
            node_type,
            verification_level,
            payload_commitment,
            label,
        }
    }

    /// Returns the node's content-addressed ID.
    pub fn node_id(&self) -> &CDAGNodeId {
        &self.node_id
    }

    /// Returns the node type.
    pub fn node_type(&self) -> CDAGNodeType {
        self.node_type
    }

    /// Returns the verification level.
    pub fn verification_level(&self) -> VerificationLevel {
        self.verification_level
    }

    /// Returns the payload commitment.
    pub fn payload_commitment(&self) -> &[u8; 32] {
        &self.payload_commitment
    }

    /// Returns the optional label.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }
}

/// Computes the content-addressed node ID.
fn compute_node_id(
    node_type: CDAGNodeType,
    verification_level: VerificationLevel,
    payload_commitment: &[u8; 32],
) -> CDAGNodeId {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-CDAG-NODE/");
    hasher.update([node_type.as_u8()]);
    hasher.update([verification_level.as_u8()]);
    hasher.update(payload_commitment);
    let result = hasher.finalize();
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&result);
    // Content-addressed IDs from SHA-256 are guaranteed non-zero with
    // overwhelming probability. If by astronomical chance it's zero,
    // set the last byte to 1.
    if bytes == [0u8; 32] {
        bytes[31] = 1;
    }
    // Safe: we just ensured it's non-zero.
    CDAGNodeId::new(bytes).unwrap_or_else(|_| {
        bytes[31] = 1;
        CDAGNodeId::new(bytes).expect("non-zero bytes")
    })
}

impl core::fmt::Display for CDAGNode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if let Some(label) = &self.label {
            write!(f, "CDAGNode({}, {}, {})", label, self.node_type.label(), self.verification_level)
        } else {
            write!(f, "CDAGNode({:?}, {}, {})", self.node_id, self.node_type.label(), self.verification_level)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_type_roundtrip() {
        for code in 0..=3u8 {
            let nt = CDAGNodeType::from_u8(code).unwrap();
            assert_eq!(nt.as_u8(), code);
        }
    }

    #[test]
    fn node_type_rejects_invalid() {
        assert!(CDAGNodeType::from_u8(4).is_err());
        assert!(CDAGNodeType::from_u8(255).is_err());
    }

    #[test]
    fn node_type_labels() {
        assert_eq!(CDAGNodeType::Input.label(), "Input");
        assert_eq!(CDAGNodeType::Computation.label(), "Computation");
        assert_eq!(CDAGNodeType::Output.label(), "Output");
        assert_eq!(CDAGNodeType::Aggregation.label(), "Aggregation");
    }

    #[test]
    fn node_creation() {
        let node = CDAGNode::new(
            CDAGNodeType::Input,
            VerificationLevel::CommitmentBound,
            [0xAA; 32],
            Some("test_input".to_string()),
        );
        assert_eq!(node.node_type(), CDAGNodeType::Input);
        assert_eq!(node.verification_level(), VerificationLevel::CommitmentBound);
        assert_eq!(node.payload_commitment(), &[0xAA; 32]);
        assert_eq!(node.label(), Some("test_input"));
    }

    #[test]
    fn node_id_content_addressed() {
        let n1 = CDAGNode::new(
            CDAGNodeType::Computation,
            VerificationLevel::CheckpointVerified,
            [0xBB; 32],
            None,
        );
        let n2 = CDAGNode::new(
            CDAGNodeType::Computation,
            VerificationLevel::CheckpointVerified,
            [0xBB; 32],
            None,
        );
        assert_eq!(n1.node_id(), n2.node_id());
    }

    #[test]
    fn node_id_differs_with_type() {
        let n1 = CDAGNode::new(CDAGNodeType::Input, VerificationLevel::SelfReported, [0xAA; 32], None);
        let n2 = CDAGNode::new(CDAGNodeType::Output, VerificationLevel::SelfReported, [0xAA; 32], None);
        assert_ne!(n1.node_id(), n2.node_id());
    }

    #[test]
    fn node_id_differs_with_level() {
        let n1 = CDAGNode::new(CDAGNodeType::Computation, VerificationLevel::SelfReported, [0xAA; 32], None);
        let n2 = CDAGNode::new(CDAGNodeType::Computation, VerificationLevel::FormallyProven, [0xAA; 32], None);
        assert_ne!(n1.node_id(), n2.node_id());
    }

    #[test]
    fn node_id_differs_with_payload() {
        let n1 = CDAGNode::new(CDAGNodeType::Computation, VerificationLevel::CommitmentBound, [0xAA; 32], None);
        let n2 = CDAGNode::new(CDAGNodeType::Computation, VerificationLevel::CommitmentBound, [0xBB; 32], None);
        assert_ne!(n1.node_id(), n2.node_id());
    }

    #[test]
    fn node_label_does_not_affect_id() {
        let n1 = CDAGNode::new(CDAGNodeType::Input, VerificationLevel::SelfReported, [0xCC; 32], None);
        let n2 = CDAGNode::new(CDAGNodeType::Input, VerificationLevel::SelfReported, [0xCC; 32], Some("labeled".into()));
        assert_eq!(n1.node_id(), n2.node_id());
    }

    #[test]
    fn node_display_with_label() {
        let node = CDAGNode::new(CDAGNodeType::Output, VerificationLevel::DVPVerified, [0; 32], Some("final".into()));
        let display = format!("{node}");
        assert!(display.contains("final"));
        assert!(display.contains("Output"));
    }

    #[test]
    fn node_display_without_label() {
        let node = CDAGNode::new(CDAGNodeType::Input, VerificationLevel::SelfReported, [1; 32], None);
        let display = format!("{node}");
        assert!(display.contains("Input"));
    }

    #[test]
    fn node_equality() {
        let n1 = CDAGNode::new(CDAGNodeType::Computation, VerificationLevel::TEEAttested, [0xDD; 32], None);
        let n2 = n1.clone();
        assert_eq!(n1, n2);
    }

    #[test]
    fn node_hash_consistency() {
        use std::collections::HashSet;
        let n1 = CDAGNode::new(CDAGNodeType::Input, VerificationLevel::CommitmentBound, [0xEE; 32], None);
        let n2 = n1.clone();
        let mut set = HashSet::new();
        set.insert(n1);
        assert!(set.contains(&n2));
    }
}
