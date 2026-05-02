//! Wire protocol error types.

/// Errors that can occur during wire protocol operations.
#[derive(Debug, thiserror::Error)]
pub enum WireError {
    /// Frame magic bytes are invalid (expected "VCP2").
    #[error("Invalid magic: expected VCP2, got {0:?}")]
    InvalidMagic([u8; 4]),

    /// Frame checksum does not match computed value.
    #[error("Checksum mismatch: expected {expected:#010x}, got {actual:#010x}")]
    ChecksumMismatch {
        /// Expected CRC-32C value.
        expected: u32,
        /// Actual computed CRC-32C value.
        actual: u32,
    },

    /// Frame is truncated (not enough bytes).
    #[error("Truncated frame: need {needed} bytes, got {got}")]
    TruncatedFrame {
        /// Minimum bytes required.
        needed: usize,
        /// Bytes actually available.
        got: usize,
    },

    /// Payload exceeds maximum allowed size.
    #[error("Payload too large: {size} bytes (max {max})")]
    PayloadTooLarge {
        /// Actual payload size.
        size: u32,
        /// Maximum allowed size.
        max: u32,
    },

    /// CBOR serialization error.
    #[error("CBOR encode error: {0}")]
    CborEncode(String),

    /// CBOR deserialization error.
    #[error("CBOR decode error: {0}")]
    CborDecode(String),

    /// Unknown message type code.
    #[error("Unknown message type: {0:#06x}")]
    UnknownMessageType(u16),

    /// Version negotiation failed (no common version).
    #[error("Version negotiation failed: no common version between {local:?} and {remote:?}")]
    VersionNegotiationFailed {
        /// Local supported versions.
        local: Vec<u16>,
        /// Remote supported versions.
        remote: Vec<u16>,
    },

    /// Protocol version not supported.
    #[error("Unsupported protocol version: {0:#06x}")]
    UnsupportedVersion(u16),
}
