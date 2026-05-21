//! Strongly-typed identifiers for VCP protocol entities.
//!
//! Every identifier is a newtype wrapping a fixed-size byte array.
//! This prevents accidental mixing of semantically different IDs
//! (e.g., passing an `ExecutionId` where an `AgentId` is expected).
//!
//! ## Invariants
//!
//! - All identifiers are exactly 32 bytes (256 bits), sufficient for
//!   collision resistance under birthday-bound assumptions.
//! - Zero-valued identifiers are forbidden (reserved as sentinel).
//! - Identifiers are immutable after construction.

use crate::errors::VCPError;
use core::fmt;

/// Identifies a unique AI agent (model instance) in the VCP network.
///
/// Derived from the agent's public key or attestation report hash.
/// Must be non-zero to prevent sentinel collisions.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AgentId([u8; 32]);

/// Identifies a single execution (inference run) being verified.
///
/// Typically derived from `SHA-256(agent_id || session_id || sequence_number)`.
/// Must be non-zero.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExecutionId([u8; 32]);

/// Identifies a verification proof artifact.
///
/// Derived from the content hash of the proof. Must be non-zero.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProofId([u8; 32]);

/// Identifies a checkpoint within an execution trace.
///
/// 16 bytes (128 bits) — shorter than other IDs because checkpoints
/// are scoped within an execution and don't need global uniqueness.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CheckpointId([u8; 16]);

/// Identifies a node in the Cognitive Merkle DAG.
///
/// 32 bytes, derived from the node's content hash.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CDAGNodeId([u8; 32]);

// --- Macro to reduce boilerplate for 32-byte identifiers ---

macro_rules! impl_id_32 {
    ($name:ident, $display_prefix:literal) => {
        impl $name {
            /// Creates a new identifier from raw bytes.
            ///
            /// # Errors
            ///
            /// Returns `VCPError::ZeroIdentifier` if all bytes are zero,
            /// since zero is reserved as a sentinel value.
            pub fn new(bytes: [u8; 32]) -> Result<Self, VCPError> {
                if bytes == [0u8; 32] {
                    return Err(VCPError::ZeroIdentifier {
                        type_name: stringify!($name),
                    });
                }
                Ok(Self(bytes))
            }

            /// Returns the raw byte representation.
            pub fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }

            /// Creates an identifier from a hex string.
            ///
            /// # Errors
            ///
            /// Returns `VCPError::InvalidHex` if the string is not exactly
            /// 64 hex characters or contains non-hex characters.
            pub fn from_hex(hex: &str) -> Result<Self, VCPError> {
                let bytes = hex_to_bytes_32(hex)?;
                Self::new(bytes)
            }

            /// Returns the lowercase hex representation.
            pub fn to_hex(&self) -> String {
                bytes_to_hex(&self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({}…)", $display_prefix, &self.to_hex()[..8])
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}:{}", $display_prefix, self.to_hex())
            }
        }

        impl TryFrom<[u8; 32]> for $name {
            type Error = VCPError;

            fn try_from(bytes: [u8; 32]) -> Result<Self, Self::Error> {
                Self::new(bytes)
            }
        }

        impl TryFrom<&[u8]> for $name {
            type Error = VCPError;

            fn try_from(slice: &[u8]) -> Result<Self, Self::Error> {
                if slice.len() != 32 {
                    return Err(VCPError::InvalidIdentifierLength {
                        type_name: stringify!($name),
                        expected: 32,
                        actual: slice.len(),
                    });
                }
                let mut bytes = [0u8; 32];
                bytes.copy_from_slice(slice);
                Self::new(bytes)
            }
        }

        impl AsRef<[u8]> for $name {
            fn as_ref(&self) -> &[u8] {
                &self.0
            }
        }
    };
}

impl_id_32!(AgentId, "agent");
impl_id_32!(ExecutionId, "exec");
impl_id_32!(ProofId, "proof");
impl_id_32!(CDAGNodeId, "cdag");

// --- CheckpointId (16 bytes, separate implementation) ---

impl CheckpointId {
    /// Creates a new checkpoint identifier from raw bytes.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::ZeroIdentifier` if all bytes are zero.
    pub fn new(bytes: [u8; 16]) -> Result<Self, VCPError> {
        if bytes == [0u8; 16] {
            return Err(VCPError::ZeroIdentifier {
                type_name: "CheckpointId",
            });
        }
        Ok(Self(bytes))
    }

    /// Returns the raw byte representation.
    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// Returns the lowercase hex representation.
    pub fn to_hex(&self) -> String {
        bytes_to_hex(&self.0)
    }
}

impl fmt::Debug for CheckpointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ckpt({}…)", &self.to_hex()[..8])
    }
}

impl fmt::Display for CheckpointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ckpt:{}", self.to_hex())
    }
}

impl TryFrom<[u8; 16]> for CheckpointId {
    type Error = VCPError;

    fn try_from(bytes: [u8; 16]) -> Result<Self, Self::Error> {
        Self::new(bytes)
    }
}

impl AsRef<[u8]> for CheckpointId {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

// --- Hex utilities ---

fn hex_to_bytes_32(hex: &str) -> Result<[u8; 32], VCPError> {
    if hex.len() != 64 {
        return Err(VCPError::InvalidHex {
            reason: format!("expected 64 hex chars, got {}", hex.len()),
        });
    }
    let mut bytes = [0u8; 32];
    for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
        let hi = hex_nibble(chunk[0])?;
        let lo = hex_nibble(chunk[1])?;
        bytes[i] = (hi << 4) | lo;
    }
    Ok(bytes)
}

fn hex_nibble(byte: u8) -> Result<u8, VCPError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(VCPError::InvalidHex {
            reason: format!("invalid hex character: {}", byte as char),
        }),
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_id_rejects_zero() {
        let result = AgentId::new([0u8; 32]);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            VCPError::ZeroIdentifier { .. }
        ));
    }

    #[test]
    fn agent_id_accepts_nonzero() {
        let mut bytes = [0u8; 32];
        bytes[0] = 1;
        let id = AgentId::new(bytes).unwrap();
        assert_eq!(id.as_bytes()[0], 1);
    }

    #[test]
    fn execution_id_rejects_zero() {
        assert!(ExecutionId::new([0u8; 32]).is_err());
    }

    #[test]
    fn proof_id_rejects_zero() {
        assert!(ProofId::new([0u8; 32]).is_err());
    }

    #[test]
    fn checkpoint_id_rejects_zero() {
        assert!(CheckpointId::new([0u8; 16]).is_err());
    }

    #[test]
    fn checkpoint_id_accepts_nonzero() {
        let mut bytes = [0u8; 16];
        bytes[15] = 0xFF;
        let id = CheckpointId::new(bytes).unwrap();
        assert_eq!(id.as_bytes()[15], 0xFF);
    }

    #[test]
    fn agent_id_hex_roundtrip() {
        let hex = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        let id = AgentId::from_hex(hex).unwrap();
        assert_eq!(id.to_hex(), hex);
    }

    #[test]
    fn agent_id_from_hex_wrong_length() {
        assert!(AgentId::from_hex("0102").is_err());
    }

    #[test]
    fn agent_id_from_hex_invalid_chars() {
        let hex = "zz02030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        assert!(AgentId::from_hex(hex).is_err());
    }

    #[test]
    fn agent_id_display_format() {
        let mut bytes = [0xABu8; 32];
        bytes[0] = 0x01;
        let id = AgentId::new(bytes).unwrap();
        let display = format!("{id}");
        assert!(display.starts_with("agent:"));
        assert_eq!(display.len(), 6 + 64); // "agent:" + 64 hex chars
    }

    #[test]
    fn agent_id_debug_format_truncated() {
        let bytes = [0xFFu8; 32];
        let id = AgentId::new(bytes).unwrap();
        let debug = format!("{id:?}");
        assert!(debug.starts_with("agent("));
        assert!(debug.contains("…)"));
    }

    #[test]
    fn different_id_types_not_interchangeable() {
        // This is a compile-time guarantee; this test documents intent.
        let bytes = [1u8; 32];
        let agent = AgentId::new(bytes).unwrap();
        let exec = ExecutionId::new(bytes).unwrap();
        // agent and exec have the same bytes but are different types.
        assert_eq!(agent.as_bytes(), exec.as_bytes());
        // Cannot compare directly: agent == exec would not compile.
    }

    #[test]
    fn try_from_slice_correct_length() {
        let bytes = [42u8; 32];
        let id = AgentId::try_from(bytes.as_slice()).unwrap();
        assert_eq!(id.as_bytes(), &bytes);
    }

    #[test]
    fn try_from_slice_wrong_length() {
        let bytes = [42u8; 16];
        let result = AgentId::try_from(bytes.as_slice());
        assert!(result.is_err());
    }

    #[test]
    fn equality_and_hash_consistency() {
        use std::collections::HashSet;
        let bytes_a = [1u8; 32];
        let bytes_b = [2u8; 32];
        let id_a1 = AgentId::new(bytes_a).unwrap();
        let id_a2 = AgentId::new(bytes_a).unwrap();
        let id_b = AgentId::new(bytes_b).unwrap();

        assert_eq!(id_a1, id_a2);
        assert_ne!(id_a1, id_b);

        let mut set = HashSet::new();
        set.insert(id_a1);
        assert!(set.contains(&id_a2));
        assert!(!set.contains(&id_b));
    }

    #[test]
    fn cdag_node_id_roundtrip() {
        let bytes = [0xDE; 32];
        let id = CDAGNodeId::new(bytes).unwrap();
        let hex = id.to_hex();
        assert_eq!(hex.len(), 64);
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
