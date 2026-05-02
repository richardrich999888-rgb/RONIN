//! CMDAG edge types.
//!
//! Edges in the Cognitive Merkle DAG represent dependencies between
//! computation steps. Each edge is typed to distinguish data flow
//! from control flow and verification relationships.
//!
//! ## Edge Types (Section 9.2)
//!
//! - **DataFlow**: The target node consumes data produced by the source.
//! - **Control**: The target node's execution depends on the source's completion.
//! - **Verification**: The target node verifies the source node's output.

use vcp_types::errors::VCPError;
use vcp_types::identifiers::CDAGNodeId;

/// Type of edge in the Cognitive Merkle DAG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CDAGEdgeType {
    /// Data dependency: target consumes data from source.
    DataFlow,
    /// Control dependency: target runs after source completes.
    Control,
    /// Verification: target verifies source's output.
    Verification,
}

impl CDAGEdgeType {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::DataFlow => 0,
            Self::Control => 1,
            Self::Verification => 2,
        }
    }

    /// Creates an edge type from its wire code.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` if the code is not recognized.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0 => Ok(Self::DataFlow),
            1 => Ok(Self::Control),
            2 => Ok(Self::Verification),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "cdag_edge_type",
                value: code.to_string(),
                min: "0".to_string(),
                max: "2".to_string(),
            }),
        }
    }

    /// Returns a human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::DataFlow => "DataFlow",
            Self::Control => "Control",
            Self::Verification => "Verification",
        }
    }
}

/// A directed edge in the Cognitive Merkle DAG.
///
/// Represents a dependency from `source` to `target` with a given type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CDAGEdge {
    /// The source node (producer/predecessor).
    source: CDAGNodeId,
    /// The target node (consumer/successor).
    target: CDAGNodeId,
    /// The type of dependency.
    edge_type: CDAGEdgeType,
}

impl CDAGEdge {
    /// Creates a new directed edge.
    ///
    /// # Arguments
    ///
    /// * `source` — The source (producer) node.
    /// * `target` — The target (consumer) node.
    /// * `edge_type` — The type of dependency.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::CanonicalOverflow` if source == target (self-loops
    /// are not allowed in a DAG).
    pub fn new(
        source: CDAGNodeId,
        target: CDAGNodeId,
        edge_type: CDAGEdgeType,
    ) -> Result<Self, VCPError> {
        if source == target {
            return Err(VCPError::CanonicalOverflow {
                description: "self-loop: source == target in CDAG edge".to_string(),
            });
        }

        Ok(Self {
            source,
            target,
            edge_type,
        })
    }

    /// Returns the source node ID.
    pub fn source(&self) -> &CDAGNodeId {
        &self.source
    }

    /// Returns the target node ID.
    pub fn target(&self) -> &CDAGNodeId {
        &self.target
    }

    /// Returns the edge type.
    pub fn edge_type(&self) -> CDAGEdgeType {
        self.edge_type
    }
}

impl core::fmt::Display for CDAGEdge {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{:?} --[{}]--> {:?}",
            self.source,
            self.edge_type.label(),
            self.target
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node_id(n: u8) -> CDAGNodeId {
        let mut bytes = [0u8; 32];
        bytes[0] = n;
        bytes[31] = 1; // Ensure non-zero.
        CDAGNodeId::new(bytes).unwrap()
    }

    #[test]
    fn edge_type_roundtrip() {
        for code in 0..=2u8 {
            let et = CDAGEdgeType::from_u8(code).unwrap();
            assert_eq!(et.as_u8(), code);
        }
    }

    #[test]
    fn edge_type_rejects_invalid() {
        assert!(CDAGEdgeType::from_u8(3).is_err());
        assert!(CDAGEdgeType::from_u8(255).is_err());
    }

    #[test]
    fn edge_type_labels() {
        assert_eq!(CDAGEdgeType::DataFlow.label(), "DataFlow");
        assert_eq!(CDAGEdgeType::Control.label(), "Control");
        assert_eq!(CDAGEdgeType::Verification.label(), "Verification");
    }

    #[test]
    fn edge_creation_valid() {
        let a = make_node_id(1);
        let b = make_node_id(2);
        let edge = CDAGEdge::new(a, b, CDAGEdgeType::DataFlow).unwrap();
        assert_eq!(edge.source(), &make_node_id(1));
        assert_eq!(edge.target(), &make_node_id(2));
        assert_eq!(edge.edge_type(), CDAGEdgeType::DataFlow);
    }

    #[test]
    fn edge_rejects_self_loop() {
        let a = make_node_id(1);
        let result = CDAGEdge::new(a, a, CDAGEdgeType::Control);
        assert!(result.is_err());
    }

    #[test]
    fn edge_equality() {
        let a = make_node_id(1);
        let b = make_node_id(2);
        let e1 = CDAGEdge::new(a, b, CDAGEdgeType::DataFlow).unwrap();
        let e2 = CDAGEdge::new(a, b, CDAGEdgeType::DataFlow).unwrap();
        assert_eq!(e1, e2);
    }

    #[test]
    fn edge_different_type_not_equal() {
        let a = make_node_id(1);
        let b = make_node_id(2);
        let e1 = CDAGEdge::new(a, b, CDAGEdgeType::DataFlow).unwrap();
        let e2 = CDAGEdge::new(a, b, CDAGEdgeType::Control).unwrap();
        assert_ne!(e1, e2);
    }

    #[test]
    fn edge_display() {
        let a = make_node_id(1);
        let b = make_node_id(2);
        let edge = CDAGEdge::new(a, b, CDAGEdgeType::Verification).unwrap();
        let display = format!("{edge}");
        assert!(display.contains("Verification"));
    }

    #[test]
    fn edge_hash_consistency() {
        use std::collections::HashSet;
        let a = make_node_id(1);
        let b = make_node_id(2);
        let e1 = CDAGEdge::new(a, b, CDAGEdgeType::DataFlow).unwrap();
        let e2 = e1.clone();
        let mut set = HashSet::new();
        set.insert(e1);
        assert!(set.contains(&e2));
    }
}
