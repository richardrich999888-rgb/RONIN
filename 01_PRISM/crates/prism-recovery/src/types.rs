//! Core types for CRIB+DPRL recovery system.

use prism_types::crypto::DilithiumSignature;

/// Content modality for fingerprint computation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ContentModality {
    /// Still image.
    Image,
    /// Video stream.
    Video,
    /// Audio content.
    Audio,
    /// Text content.
    Text,
}

impl ContentModality {
    /// Returns the equivalent `prism_types::content::Modality`.
    pub fn to_prism_modality(&self) -> prism_types::content::Modality {
        match self {
            Self::Image => prism_types::content::Modality::Image,
            Self::Video => prism_types::content::Modality::Video,
            Self::Audio => prism_types::content::Modality::Audio,
            Self::Text => prism_types::content::Modality::Text,
        }
    }
}

/// Version of the fingerprint algorithm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FingerprintVersion {
    /// Version 1: PerceptualHash(DCT-based) + EntropySignature(32 bytes quantized).
    V1,
}

impl FingerprintVersion {
    pub(crate) fn tag(&self) -> u8 {
        match self { Self::V1 => 0x01 }
    }
}

/// Content-intrinsic fingerprint that survives metadata stripping and re-encoding.
///
/// # Dual Fingerprint Design
///
/// The fingerprint combines two independent measures:
///
/// 1. **Perceptual Hash** (from CAPE): captures visual/auditory structure.
///    Compared via Hamming distance. Must differ by < `perceptual_threshold` bits
///    for two content pieces to be considered matching.
///
/// 2. **Entropy Signature**: quantized multi-scale entropy profile (32 bytes).
///    Compared via cosine similarity. Must exceed `entropy_threshold` for a match.
///
/// Both must pass independently (AND logic) for content to match.
/// This prevents false positives from visually similar but information-theoretically
/// different content.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentFingerprint {
    /// Perceptual hash (modality-specific, variable length).
    pub perceptual_hash: Vec<u8>,
    /// Quantized entropy signature: multi-scale entropy values bucketed into 32 bytes.
    pub entropy_signature: [u8; 32],
    /// Content modality.
    pub modality: ContentModality,
    /// Fingerprint algorithm version.
    pub version: FingerprintVersion,
}

impl ContentFingerprint {
    /// Serializes the fingerprint to canonical bytes for storage in DHT.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.push(self.version.tag());
        buf.push(match self.modality {
            ContentModality::Image => 0x00,
            ContentModality::Video => 0x01,
            ContentModality::Audio => 0x02,
            ContentModality::Text => 0x03,
        });
        buf.extend_from_slice(&(self.perceptual_hash.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.perceptual_hash);
        buf.extend_from_slice(&self.entropy_signature);
        buf
    }
}

/// Recovery record stored in the BFT-DHT.
///
/// One record per certified piece of content.
/// The fingerprint is the DHT key; the CPC bytes are the value.
#[derive(Debug, Clone)]
pub struct RecoveryRecord {
    /// The content fingerprint (DHT lookup key).
    pub fingerprint: ContentFingerprint,
    /// SHA3-256 hash of the full CPC.
    pub cpc_hash: [u8; 32],
    /// Serialized CPC bytes.
    pub cpc_bytes: Vec<u8>,
    /// AMIS entity identity of the original creator.
    pub creator_entity_id: [u8; 32],
    /// Registration timestamp (milliseconds since epoch).
    pub registration_timestamp: u64,
    /// Dilithium-3 signature over the record (placeholder — signing via prism-crypto port).
    pub signature: DilithiumSignature,
}

impl RecoveryRecord {
    /// Serializes the record (excluding signature) to canonical bytes.
    pub fn canonical_bytes_unsigned(&self) -> Vec<u8> {
        let mut buf = self.fingerprint.canonical_bytes();
        buf.extend_from_slice(&self.cpc_hash);
        buf.extend_from_slice(&(self.cpc_bytes.len() as u64).to_be_bytes());
        buf.extend_from_slice(&self.cpc_bytes);
        buf.extend_from_slice(&self.creator_entity_id);
        buf.extend_from_slice(&self.registration_timestamp.to_be_bytes());
        buf
    }
}

/// Result of a recovery attempt.
#[derive(Debug, Clone)]
pub struct RecoveryResult {
    /// Was a matching record found?
    pub found: bool,
    /// The recovered CPC bytes (if found).
    pub recovered_cpc_bytes: Option<Vec<u8>>,
    /// Normalized match distance (0.0 = perfect match, 1.0 = no match).
    pub match_distance: f64,
    /// Was content modification detected since original certification?
    pub modification_detected: bool,
    /// Overall confidence in the recovery result.
    pub confidence: f64,
}

/// Errors during fingerprint registration.
#[derive(Debug, Clone, PartialEq)]
pub enum RegistrationError {
    /// Content is empty.
    EmptyContent,
    /// DHT storage failed.
    DhtError(String),
    /// Duplicate registration detected (same fingerprint, same CPC).
    DuplicateRegistration,
    /// Conflicting registration (same fingerprint, different CPC — possible attack).
    ConflictingRegistration,
}

/// Errors during provenance recovery.
#[derive(Debug, Clone, PartialEq)]
pub enum RecoveryError {
    /// Content is empty.
    EmptyContent,
    /// DHT lookup failed.
    DhtError(String),
}

impl std::fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyContent => write!(f, "Content is empty"),
            Self::DhtError(e) => write!(f, "DHT error: {}", e),
            Self::DuplicateRegistration => write!(f, "Duplicate registration"),
            Self::ConflictingRegistration => write!(f, "Conflicting registration (possible attack)"),
        }
    }
}

impl std::fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyContent => write!(f, "Content is empty"),
            Self::DhtError(e) => write!(f, "DHT lookup failed: {}", e),
        }
    }
}
