//! Shared types and error definitions for the PRISM ↔ C2PA compatibility layer.
//!
//! All public-facing types used across the crate are defined here, along with
//! the custom assertion label constants for the `prism.*` C2PA namespace.

use thiserror::Error;

// ═══════════════════════════════════════════════════════════════════════════
// Custom C2PA Assertion Labels
// ═══════════════════════════════════════════════════════════════════════════

/// C2PA custom assertion label for EACD Authenticity Entropy Score.
pub const LABEL_EACD: &str = "prism.eacd.v1";
/// C2PA custom assertion label for MPCV BFT attestation.
pub const LABEL_MPCV: &str = "prism.mpcv.v1";
/// C2PA custom assertion label for AMIS AI entity identity.
pub const LABEL_AMIS: &str = "prism.amis.v1";
/// C2PA custom assertion label for multi-scale entropy profile.
pub const LABEL_ENTROPY: &str = "prism.entropy.v1";
/// C2PA custom assertion label for a reference to the PRISM CPC.
pub const LABEL_CPC: &str = "prism.cpc.v1";
/// C2PA custom assertion label for the post-quantum Dilithium-3 signature upgrade.
pub const LABEL_PQC: &str = "prism.pqc.v1";

// ═══════════════════════════════════════════════════════════════════════════
// Trust Level
// ═══════════════════════════════════════════════════════════════════════════

/// Combined trust level computed from C2PA + PRISM signals.
///
/// This is the primary value-add over raw C2PA: C2PA tells you what the
/// creator *claims*, PRISM tells you what the content actually *is*.
#[derive(Debug, Clone, PartialEq)]
pub enum TrustLevel {
    /// C2PA valid + EACD confirms natural (score > 0.7) + optional MPCV quorum agrees.
    ///
    /// This is the highest trust level achievable. All signals agree.
    VerifiedAuthentic {
        /// Aggregate confidence score in [0, 1]
        confidence: f64,
    },
    /// C2PA valid + EACD confirms AI-generated (score < 0.3) + content properly labeled.
    ///
    /// Content is synthetic, but the creator honestly declared it.
    VerifiedSynthetic {
        /// Aggregate confidence score in [0, 1]
        confidence: f64,
    },
    /// C2PA claims natural origin, but EACD detects AI generation (score < 0.3).
    ///
    /// This is the "someone lied" case. The most important alert to surface.
    Suspicious {
        /// EACD authenticity entropy score (low = more AI-like)
        eacd_score: f64,
        /// The claim made in the C2PA manifest
        c2pa_claim: String,
    },
    /// No C2PA manifest was found; trust is based on EACD detection alone.
    UnverifiedWithDetection {
        /// EACD authenticity entropy score
        eacd_score: f64,
    },
    /// Insufficient data to make any determination.
    Unknown,
}

// ═══════════════════════════════════════════════════════════════════════════
// PQC Upgrade Report
// ═══════════════════════════════════════════════════════════════════════════

/// Result of a post-quantum signature upgrade operation.
#[derive(Debug, Clone)]
pub struct PqcUpgradeReport {
    /// Hash of the C2PA manifest claim bytes that were signed
    pub manifest_hash: Vec<u8>,
    /// Whether the original C2PA signature is still valid
    pub original_c2pa_valid: bool,
    /// Whether the new Dilithium-3 signature was successfully added
    pub pqc_assertion_added: bool,
    /// Output file path
    pub output_path: String,
}

// ═══════════════════════════════════════════════════════════════════════════
// Error Types
// ═══════════════════════════════════════════════════════════════════════════

/// Errors that can occur in the PRISM ↔ C2PA compatibility layer.
#[derive(Debug, Error)]
pub enum PrismC2paError {
    /// Error from the C2PA SDK.
    #[error("C2PA SDK error: {0}")]
    C2pa(String),

    /// Error from PRISM core logic.
    #[error("PRISM core error: {0}")]
    PrismCore(String),

    /// Error during Dilithium-3 signing.
    #[error("Dilithium-3 signing error: {0}")]
    DilithiumSign(String),

    /// Error during Dilithium-3 signature verification.
    #[error("Dilithium-3 verification error: {0}")]
    DilithiumVerify(String),

    /// Error from the EACD detection pipeline.
    #[error("EACD detection error: {0}")]
    EacdDetection(String),

    /// Error in the MPCV quorum computation.
    #[error("MPCV quorum error: {0}")]
    MpcvQuorum(String),

    /// A field could not be converted between PRISM and C2PA representations.
    #[error("Manifest bridge error: field `{field}` is not convertible: {reason}")]
    BridgeConversion {
        /// The field name that could not be converted
        field: String,
        /// The reason the conversion failed
        reason: String,
    },

    /// Content modality is not supported by this operation.
    #[error("Unsupported content modality: {0}")]
    UnsupportedModality(String),

    /// I/O error accessing a file.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Serialization or deserialization failed.
    #[error("Serialization error: {0}")]
    Serialization(String),

    /// Content was empty (zero bytes), which is not allowed.
    #[error("Content is empty — cannot process zero-byte content")]
    EmptyContent,
}

impl From<serde_json::Error> for PrismC2paError {
    fn from(e: serde_json::Error) -> Self {
        Self::Serialization(e.to_string())
    }
}
