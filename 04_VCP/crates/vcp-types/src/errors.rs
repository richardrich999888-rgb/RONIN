//! Error types for the VCP protocol.
//!
//! All errors are represented as a single enum `VCPError` that maps to
//! wire error codes (Section 20.4). This ensures consistent error handling
//! across the protocol stack.
//!
//! ## Design
//!
//! - Every variant carries enough context for debugging without leaking secrets.
//! - Wire codes are `u16` for compact serialization.
//! - All verification failures are explicit — no silent degradation.

use thiserror::Error;

/// Top-level error type for the VCP protocol.
///
/// Each variant maps to a wire error code for protocol-level error reporting.
/// Verification failures always produce `Err`, never silently pass (fail-closed).
#[derive(Debug, Error, Clone, PartialEq)]
pub enum VCPError {
    // --- Identifier errors (0x01xx) ---
    /// An all-zero identifier was provided where a non-zero value is required.
    #[error("zero identifier not allowed for {type_name}")]
    ZeroIdentifier {
        /// The type name of the identifier (e.g., "AgentId").
        type_name: &'static str,
    },

    /// An identifier has the wrong byte length.
    #[error("{type_name}: expected {expected} bytes, got {actual}")]
    InvalidIdentifierLength {
        /// The type name of the identifier.
        type_name: &'static str,
        /// Expected byte length.
        expected: usize,
        /// Actual byte length provided.
        actual: usize,
    },

    /// Invalid hexadecimal string.
    #[error("invalid hex: {reason}")]
    InvalidHex {
        /// Description of the hex parsing failure.
        reason: String,
    },

    // --- Commitment errors (0x02xx) ---
    /// An unrecognized domain string was used for domain-separated hashing.
    #[error("invalid commitment domain: \"{domain}\"")]
    InvalidDomain {
        /// The rejected domain string.
        domain: String,
    },

    /// A commitment verification failed — computed and provided commitments differ.
    #[error("commitment mismatch: expected {expected}, got {actual}")]
    CommitmentMismatch {
        /// Hex of the expected commitment.
        expected: String,
        /// Hex of the actual commitment.
        actual: String,
    },

    // --- Canonical arithmetic errors (0x03xx) ---
    /// Input to canonical conversion is NaN, which has no deterministic representation.
    #[error("cannot convert NaN to canonical form")]
    CanonicalNaN,

    /// Input to canonical conversion is infinite, which exceeds representable range.
    #[error("cannot convert infinity to canonical form")]
    CanonicalInfinity,

    /// A canonical arithmetic operation would overflow the `i64` mantissa.
    #[error("canonical overflow: value {description} exceeds i64 range")]
    CanonicalOverflow {
        /// Description of the value that caused overflow.
        description: String,
    },

    /// An invalid precision level was specified for canonical conversion.
    #[error("invalid CAP precision: scale {scale} not in valid range")]
    InvalidPrecision {
        /// The scale value that was rejected.
        scale: u8,
    },

    /// A statistics computation received an empty input sequence.
    #[error("empty input for statistical computation: {operation}")]
    EmptyInput {
        /// Name of the statistical operation.
        operation: &'static str,
    },

    /// A statistics computation requires at least N samples.
    #[error("{operation} requires at least {required} samples, got {actual}")]
    InsufficientSamples {
        /// Name of the statistical operation.
        operation: &'static str,
        /// Minimum samples required.
        required: usize,
        /// Actual sample count.
        actual: usize,
    },

    // --- Verification errors (0x04xx) ---
    /// The Merkle root in a proof does not match the recomputed root.
    #[error("merkle root mismatch")]
    MerkleRootMismatch,

    /// Checkpoint step numbers are not strictly monotonically increasing.
    #[error("checkpoints not monotonically ordered")]
    CheckpointsNotMonotonic,

    /// Entropy values in a checkpoint sequence decrease, violating the second law.
    #[error("entropy not monotonically non-decreasing")]
    EntropyNotMonotonic,

    /// A checkpoint has less entropy than the configured minimum per step.
    #[error("insufficient entropy at step {step}: {actual} < {minimum}")]
    InsufficientEntropy {
        /// The checkpoint step where the violation occurred.
        step: u64,
        /// The actual entropy measured.
        actual: u64,
        /// The configured minimum entropy per step.
        minimum: u64,
    },

    /// State retrieved from the independent store does not match the checkpoint commitment.
    #[error("state commitment mismatch at checkpoint {checkpoint_step}")]
    StateCommitmentMismatch {
        /// The step where the mismatch was detected.
        checkpoint_step: u64,
    },

    // --- CognoPrint errors (0x05xx) ---
    /// The nonce in a CognoPrint response does not match the challenge nonce.
    #[error("cognoprint nonce mismatch")]
    CognoPrintNonceMismatch,

    /// The challenge ID in a response does not match the expected challenge.
    #[error("cognoprint challenge ID mismatch")]
    CognoPrintChallengeIdMismatch,

    /// Mahalanobis distance exceeds the configured threshold.
    #[error("cognoprint distance {distance} exceeds threshold {threshold}")]
    CognoPrintDistanceExceeded {
        /// The computed Mahalanobis distance.
        distance: f64,
        /// The configured threshold.
        threshold: f64,
    },

    // --- Cascade errors (0x06xx) ---
    /// A cascade hop references a delegatee that doesn't match the next hop's delegator.
    #[error("cascade chain broken: hop {hop_index} delegatee != hop {next_hop} delegator")]
    CascadeChainBroken {
        /// Index of the hop with the mismatched delegatee.
        hop_index: usize,
        /// Index of the next hop.
        next_hop: usize,
    },

    /// Attempted to weaken a verification level below the current level.
    #[error("cannot weaken: target level exceeds current level")]
    CannotWeaken,

    // --- Temporal errors (0x07xx) ---
    /// The hash chain in a temporal proof has a broken link.
    #[error("temporal hash chain broken at sequence {sequence}")]
    TemporalChainBroken {
        /// Sequence number where the break was detected.
        sequence: u64,
    },

    /// Insufficient TSA timestamps for the configured minimum.
    #[error("insufficient TSA timestamps: {actual} < {required}")]
    InsufficientTimestamps {
        /// Number of timestamps provided.
        actual: usize,
        /// Minimum required.
        required: usize,
    },

    /// TSA timestamps exceed the allowed consensus tolerance.
    #[error("timestamp consensus exceeded: spread {spread_ms}ms > tolerance {tolerance_ms}ms")]
    TimestampConsensusExceeded {
        /// The spread between earliest and latest timestamps in milliseconds.
        spread_ms: u64,
        /// The configured tolerance in milliseconds.
        tolerance_ms: u64,
    },

    /// A proof has expired according to the freshness policy.
    #[error("proof expired: age {age_seconds}s exceeds validity {validity_seconds}s")]
    ProofExpired {
        /// Age of the proof in seconds.
        age_seconds: u64,
        /// Maximum validity period in seconds.
        validity_seconds: u64,
    },

    // --- Physics errors (0x08xx) ---
    /// Measured energy is below the Landauer thermodynamic floor.
    #[error("energy below Landauer floor: measured {measured_j}J < floor {floor_j}J")]
    BelowLandauerFloor {
        /// Measured energy in joules.
        measured_j: f64,
        /// Computed Landauer floor in joules.
        floor_j: f64,
    },

    /// Claimed computation rate exceeds the Margolus-Levitin ceiling.
    #[error("rate exceeds Margolus-Levitin ceiling: {claimed_ops_per_sec} > {ceiling_ops_per_sec}")]
    ExceedsMLCeiling {
        /// Claimed operations per second.
        claimed_ops_per_sec: f64,
        /// Computed ML ceiling.
        ceiling_ops_per_sec: f64,
    },

    /// Model substitution detected via energy analysis.
    #[error("model substitution suspected: energy ratio {ratio:.2} below threshold {threshold:.2}")]
    ModelSubstitutionDetected {
        /// Ratio of measured energy to expected minimum.
        ratio: f64,
        /// Detection threshold.
        threshold: f64,
    },

    // --- Wire protocol errors (0x09xx) ---
    /// The frame magic bytes do not match "VCP2".
    #[error("invalid frame magic")]
    InvalidFrameMagic,

    /// No mutually supported protocol version.
    #[error("no compatible protocol version")]
    VersionMismatch,

    /// Frame payload exceeds maximum allowed size.
    #[error("frame too large: {size} bytes > {max} bytes")]
    FrameTooLarge {
        /// Actual frame size.
        size: u32,
        /// Maximum allowed size.
        max: u32,
    },

    /// CRC32C checksum verification failed.
    #[error("frame CRC mismatch")]
    CrcMismatch,

    /// CBOR deserialization failed.
    #[error("CBOR decode error: {reason}")]
    CborDecodeError {
        /// Description of the CBOR error.
        reason: String,
    },

    // --- Configuration errors (0x0Axx) ---
    /// A required configuration parameter was not provided.
    #[error("missing configuration: {parameter}")]
    MissingConfiguration {
        /// The missing parameter name.
        parameter: &'static str,
    },

    /// A configuration value is out of the valid range.
    #[error("invalid configuration: {parameter} = {value} not in [{min}, {max}]")]
    InvalidConfigValue {
        /// Parameter name.
        parameter: &'static str,
        /// The invalid value (as string for display).
        value: String,
        /// Minimum valid value.
        min: String,
        /// Maximum valid value.
        max: String,
    },

    // --- DVP errors (0x0Bxx) ---
    /// KL divergence exceeds the configured threshold.
    #[error("DVP KL divergence {kl} exceeds threshold {threshold}")]
    DVPKLExceeded {
        /// The computed KL divergence.
        kl: f64,
        /// The configured threshold.
        threshold: f64,
    },

    /// Spearman rank correlation is below the configured threshold.
    #[error("DVP Spearman rho {rho} below threshold {threshold}")]
    DVPSpearmanBelowThreshold {
        /// The computed Spearman rho.
        rho: f64,
        /// The configured threshold.
        threshold: f64,
    },

    // --- Runtime verification errors (0x0Cxx) ---
    /// Execution trace has no steps.
    #[error("execution trace is empty: no steps recorded")]
    TraceEmpty,

    /// Replay seed does not match the original trace seed.
    #[error("trace seed mismatch: expected {expected}, got {actual}")]
    TraceSeedMismatch {
        /// Expected seed from the original trace.
        expected: u64,
        /// Actual seed used during replay.
        actual: u64,
    },

    /// Replay input hash does not match the original trace.
    #[error("trace input hash mismatch")]
    TraceInputMismatch,

    /// Step-level output mismatch detected during replay.
    #[error("replay divergence at step {step_index}")]
    ReplayDivergence {
        /// The step index where divergence was detected.
        step_index: usize,
    },

    /// Ed25519 signature verification failed on a cognition proof.
    #[error("proof signature invalid")]
    ProofSignatureInvalid,

    /// Merkle root in cognition proof does not match recomputed root.
    #[error("proof merkle root invalid")]
    ProofMerkleInvalid,

    /// Overall trace hash does not match the hash in the proof.
    #[error("proof trace hash mismatch")]
    ProofTraceHashMismatch,
}

impl VCPError {
    /// Returns the wire error code for this error variant.
    ///
    /// Wire codes are stable across protocol versions and used for
    /// machine-readable error reporting in VCP frames.
    pub fn wire_code(&self) -> u16 {
        match self {
            Self::ZeroIdentifier { .. } => 0x0100,
            Self::InvalidIdentifierLength { .. } => 0x0101,
            Self::InvalidHex { .. } => 0x0102,

            Self::InvalidDomain { .. } => 0x0200,
            Self::CommitmentMismatch { .. } => 0x0201,

            Self::CanonicalNaN => 0x0300,
            Self::CanonicalInfinity => 0x0301,
            Self::CanonicalOverflow { .. } => 0x0302,
            Self::InvalidPrecision { .. } => 0x0303,
            Self::EmptyInput { .. } => 0x0304,
            Self::InsufficientSamples { .. } => 0x0305,

            Self::MerkleRootMismatch => 0x0400,
            Self::CheckpointsNotMonotonic => 0x0401,
            Self::EntropyNotMonotonic => 0x0402,
            Self::InsufficientEntropy { .. } => 0x0403,
            Self::StateCommitmentMismatch { .. } => 0x0404,

            Self::CognoPrintNonceMismatch => 0x0500,
            Self::CognoPrintChallengeIdMismatch => 0x0501,
            Self::CognoPrintDistanceExceeded { .. } => 0x0502,

            Self::CascadeChainBroken { .. } => 0x0600,
            Self::CannotWeaken => 0x0601,

            Self::TemporalChainBroken { .. } => 0x0700,
            Self::InsufficientTimestamps { .. } => 0x0701,
            Self::TimestampConsensusExceeded { .. } => 0x0702,
            Self::ProofExpired { .. } => 0x0703,

            Self::BelowLandauerFloor { .. } => 0x0800,
            Self::ExceedsMLCeiling { .. } => 0x0801,
            Self::ModelSubstitutionDetected { .. } => 0x0802,

            Self::InvalidFrameMagic => 0x0900,
            Self::VersionMismatch => 0x0901,
            Self::FrameTooLarge { .. } => 0x0902,
            Self::CrcMismatch => 0x0903,
            Self::CborDecodeError { .. } => 0x0904,

            Self::MissingConfiguration { .. } => 0x0A00,
            Self::InvalidConfigValue { .. } => 0x0A01,

            Self::DVPKLExceeded { .. } => 0x0B00,
            Self::DVPSpearmanBelowThreshold { .. } => 0x0B01,

            Self::TraceEmpty => 0x0C00,
            Self::TraceSeedMismatch { .. } => 0x0C01,
            Self::TraceInputMismatch => 0x0C02,
            Self::ReplayDivergence { .. } => 0x0C03,
            Self::ProofSignatureInvalid => 0x0C04,
            Self::ProofMerkleInvalid => 0x0C05,
            Self::ProofTraceHashMismatch => 0x0C06,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_codes_are_unique() {
        // Verify that all wire codes are unique by constructing representative errors.
        let errors: Vec<VCPError> = vec![
            VCPError::ZeroIdentifier { type_name: "X" },
            VCPError::InvalidIdentifierLength { type_name: "X", expected: 32, actual: 16 },
            VCPError::InvalidHex { reason: "x".into() },
            VCPError::InvalidDomain { domain: "x".into() },
            VCPError::CommitmentMismatch { expected: "a".into(), actual: "b".into() },
            VCPError::CanonicalNaN,
            VCPError::CanonicalInfinity,
            VCPError::CanonicalOverflow { description: "x".into() },
            VCPError::InvalidPrecision { scale: 0 },
            VCPError::EmptyInput { operation: "x" },
            VCPError::InsufficientSamples { operation: "x", required: 2, actual: 1 },
            VCPError::MerkleRootMismatch,
            VCPError::CheckpointsNotMonotonic,
            VCPError::EntropyNotMonotonic,
            VCPError::InsufficientEntropy { step: 0, actual: 0, minimum: 1 },
            VCPError::StateCommitmentMismatch { checkpoint_step: 0 },
            VCPError::CognoPrintNonceMismatch,
            VCPError::CognoPrintChallengeIdMismatch,
            VCPError::CognoPrintDistanceExceeded { distance: 1.0, threshold: 0.5 },
            VCPError::CascadeChainBroken { hop_index: 0, next_hop: 1 },
            VCPError::CannotWeaken,
            VCPError::TemporalChainBroken { sequence: 0 },
            VCPError::InsufficientTimestamps { actual: 0, required: 1 },
            VCPError::TimestampConsensusExceeded { spread_ms: 100, tolerance_ms: 50 },
            VCPError::ProofExpired { age_seconds: 100, validity_seconds: 60 },
            VCPError::BelowLandauerFloor { measured_j: 0.1, floor_j: 1.0 },
            VCPError::ExceedsMLCeiling { claimed_ops_per_sec: 1e40, ceiling_ops_per_sec: 1e34 },
            VCPError::ModelSubstitutionDetected { ratio: 0.3, threshold: 0.5 },
            VCPError::InvalidFrameMagic,
            VCPError::VersionMismatch,
            VCPError::FrameTooLarge { size: 100, max: 50 },
            VCPError::CrcMismatch,
            VCPError::CborDecodeError { reason: "x".into() },
            VCPError::MissingConfiguration { parameter: "x" },
            VCPError::InvalidConfigValue { parameter: "x", value: "1".into(), min: "0".into(), max: "2".into() },
            VCPError::DVPKLExceeded { kl: 1.0, threshold: 0.5 },
            VCPError::DVPSpearmanBelowThreshold { rho: 0.3, threshold: 0.8 },
            VCPError::TraceEmpty,
            VCPError::TraceSeedMismatch { expected: 1, actual: 2 },
            VCPError::TraceInputMismatch,
            VCPError::ReplayDivergence { step_index: 0 },
            VCPError::ProofSignatureInvalid,
            VCPError::ProofMerkleInvalid,
            VCPError::ProofTraceHashMismatch,
        ];

        let codes: Vec<u16> = errors.iter().map(|e| e.wire_code()).collect();
        let mut seen = std::collections::HashSet::new();
        for (i, code) in codes.iter().enumerate() {
            assert!(
                seen.insert(code),
                "duplicate wire code 0x{:04X} at index {i}",
                code
            );
        }
    }

    #[test]
    fn wire_codes_follow_category_prefixes() {
        assert_eq!(VCPError::ZeroIdentifier { type_name: "X" }.wire_code() >> 8, 0x01);
        assert_eq!(VCPError::InvalidDomain { domain: "x".into() }.wire_code() >> 8, 0x02);
        assert_eq!(VCPError::CanonicalNaN.wire_code() >> 8, 0x03);
        assert_eq!(VCPError::MerkleRootMismatch.wire_code() >> 8, 0x04);
        assert_eq!(VCPError::CognoPrintNonceMismatch.wire_code() >> 8, 0x05);
        assert_eq!(VCPError::CannotWeaken.wire_code() >> 8, 0x06);
        assert_eq!(VCPError::TemporalChainBroken { sequence: 0 }.wire_code() >> 8, 0x07);
        assert_eq!(VCPError::BelowLandauerFloor { measured_j: 0.0, floor_j: 0.0 }.wire_code() >> 8, 0x08);
        assert_eq!(VCPError::InvalidFrameMagic.wire_code() >> 8, 0x09);
    }

    #[test]
    fn error_display_messages_are_readable() {
        let err = VCPError::InvalidDomain { domain: "evil".into() };
        assert_eq!(format!("{err}"), "invalid commitment domain: \"evil\"");

        let err = VCPError::CanonicalNaN;
        assert_eq!(format!("{err}"), "cannot convert NaN to canonical form");
    }

    #[test]
    fn error_clone_and_eq() {
        let err1 = VCPError::CanonicalNaN;
        let err2 = err1.clone();
        assert_eq!(err1, err2);
    }

    #[test]
    fn error_debug_contains_variant_name() {
        let err = VCPError::MerkleRootMismatch;
        let debug = format!("{err:?}");
        assert!(debug.contains("MerkleRootMismatch"));
    }
}
