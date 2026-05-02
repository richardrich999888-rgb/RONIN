//! Custom C2PA assertion type definitions for PRISM data.
//!
//! C2PA allows custom assertions in vendor namespaces. All PRISM assertions
//! use the `prism.*` namespace and are serializable to both JSON and CBOR.
//!
//! Assertion labels are defined in [`crate::types`].

use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════════
// prism.eacd.v1
// ═══════════════════════════════════════════════════════════════════════════

/// EACD Authenticity Entropy Score assertion for C2PA manifests.
///
/// Records the full EACD analysis result: the AES (Authenticity Entropy Score),
/// per-scale entropy features, confidence, and EACD classification.
/// Used assertion label: `prism.eacd.v1`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EacdAssertionV1 {
    /// Authenticity entropy score in [0, 1]. 0 = AI, 1 = natural.
    pub aes_score: f64,
    /// Confidence in the score in [0, 1].
    pub confidence: f64,
    /// Content modality analyzed (e.g., "Image", "Video", "Audio", "Text")
    pub modality: String,
    /// EACD classification: "Natural", "AiGenerated", "Uncertain", "Manipulated"
    pub classification: String,
    /// Version of the detection algorithm
    pub detector_version: u32,
    /// Per-feature entropy measurements
    pub features: EntropyFeaturesDto,
}

/// Serializable entropy features for use in C2PA assertions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EntropyFeaturesDto {
    /// Global byte-level entropy
    pub global: f64,
    /// Block-level spatial entropy
    pub spatial: f64,
    /// DCT/FFT frequency domain entropy
    pub spectral: f64,
    /// Inter-channel cross-entropy
    pub color_cross: f64,
    /// High-frequency noise residual entropy
    pub noise_residual: f64,
    /// Temporal entropy (null for still images/text)
    pub temporal: Option<f64>,
}

// ═══════════════════════════════════════════════════════════════════════════
// prism.mpcv.v1
// ═══════════════════════════════════════════════════════════════════════════

/// MPCV BFT quorum attestation assertion for C2PA manifests.
///
/// Records the output of the Multi-Party Content Verification protocol:
/// the quorum size, vote breakdown, committee root, and BFT verdict.
/// Used assertion label: `prism.mpcv.v1`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MpcvAssertionV1 {
    /// SHA3-256 hash of the verified content (hex)
    pub content_hash_hex: String,
    /// BFT verdict: "Authentic", "Synthetic", "Manipulated", "Uncertain", "NoCertificate"
    pub attestation_type: String,
    /// Aggregate confidence from all committee members in [0, 1]
    pub confidence: f64,
    /// Number of verifiers who voted Authentic
    pub authentic_votes: usize,
    /// Number of verifiers who voted Synthetic
    pub synthetic_votes: usize,
    /// Number of verifiers who voted Manipulated
    pub manipulated_votes: usize,
    /// Number of verifiers who voted Uncertain or NoCertificate
    pub uncertain_votes: usize,
    /// Total committee size
    pub committee_size: usize,
    /// Merkle root of the VRF-selected committee (hex)
    pub committee_root_hex: String,
    /// Timestamp when attestation was produced (ms since epoch)
    pub timestamp_ms: u64,
    /// BFT master signature over the attestation (hex)
    pub master_signature_hex: String,
}

// ═══════════════════════════════════════════════════════════════════════════
// prism.amis.v1
// ═══════════════════════════════════════════════════════════════════════════

/// AMIS AI entity identity assertion for C2PA manifests.
///
/// Binds the content to the AI entity that generated it, including:
/// the entity ID, type, capabilities, model lineage root, and
/// authorization chain hash.
/// Used assertion label: `prism.amis.v1`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AmisAssertionV1 {
    /// Entity ID (hex of SHA3-256(dilithium_pk))
    pub entity_id_hex: String,
    /// Entity type (e.g., "LargeLanguageModel", "ImageGenerationModel")
    pub entity_type: String,
    /// Dilithium-3 public key of the entity (hex)
    pub dilithium_pk_hex: String,
    /// Merkle root of the Model Lineage Tree (hex)
    pub model_lineage_root_hex: String,
    /// Parent entity ID if this was fine-tuned (hex, null if base model)
    pub parent_entity_id_hex: Option<String>,
    /// List of declared capabilities
    pub capabilities: Vec<String>,
    /// SHA3-256 hash of the authorization chain bytes (hex)
    pub authorization_chain_hash_hex: String,
    /// Creation timestamp (ms since epoch)
    pub created_at_ms: u64,
}

// ═══════════════════════════════════════════════════════════════════════════
// prism.entropy.v1
// ═══════════════════════════════════════════════════════════════════════════

/// Multi-scale entropy profile assertion for C2PA manifests.
///
/// Raw entropy measurements from CAPE certificate generation.
/// Used assertion label: `prism.entropy.v1`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EntropyAssertionV1 {
    /// Shannon entropy of output bytes
    pub output_entropy: f64,
    /// Frequency domain entropy
    pub spectral_entropy: f64,
    /// Block-level spatial entropy (null for audio/text)
    pub spatial_entropy: Option<f64>,
    /// Temporal entropy (null for images/text)
    pub temporal_entropy: Option<f64>,
    /// High-frequency noise residual entropy
    pub noise_residual_entropy: f64,
    /// Inter-channel entropy correlation (null for non-image)
    pub color_cross_entropy: Option<f64>,
    /// Token distribution entropy (null for non-text)
    pub token_entropy: Option<f64>,
    /// Min bound of generation process entropy
    pub process_entropy_min: f64,
    /// Max bound of generation process entropy
    pub process_entropy_max: f64,
}

// ═══════════════════════════════════════════════════════════════════════════
// prism.cpc.v1
// ═══════════════════════════════════════════════════════════════════════════

/// PRISM Content Provenance Certificate reference assertion for C2PA manifests.
///
/// Links the C2PA manifest back to the full CPC, including the VRF timestamp
/// and Dilithium-3 signature for independent verification.
/// Used assertion label: `prism.cpc.v1`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CpcAssertionV1 {
    /// CPC format version
    pub cpc_version: u32,
    /// SHA3-256 hash of the full CPC bytes (hex)
    pub cpc_hash_hex: String,
    /// SHA3-256 hash of the content (hex, same as C2PA hard binding)
    pub content_hash_hex: String,
    /// VRF round number used for timestamp
    pub vrf_timestamp_round: u64,
    /// VRF proof bytes (hex)
    pub vrf_proof_hex: String,
    /// Wall-clock time of certificate (ms since epoch, informational)
    pub wall_clock_ms: u64,
    /// Content modality ("Image", "Video", "Audio", "Text")
    pub modality: String,
    /// Dilithium-3 signature over the CPC (hex)
    pub dilithium_signature_hex: String,
    /// Generator entity ID (hex)
    pub generator_id_hex: String,
}

// ═══════════════════════════════════════════════════════════════════════════
// prism.pqc.v1
// ═══════════════════════════════════════════════════════════════════════════

/// Post-quantum signature upgrade assertion for C2PA manifests.
///
/// Contains a Dilithium-3 signature over the C2PA manifest claim hash.
/// Required for the PQC upgrade path for existing C2PA-signed content.
/// Used assertion label: `prism.pqc.v1`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PqcAssertionV1 {
    /// SHA3-256 hash of the C2PA manifest claim bytes (hex)
    pub manifest_hash_hex: String,
    /// Dilithium-3 signature over the manifest hash (hex)
    pub dilithium_signature_hex: String,
    /// Dilithium-3 public key of the signer (hex)
    pub dilithium_pk_hex: String,
    /// Timestamp when PQC signature was applied (ms since epoch)
    pub signed_at_ms: u64,
    /// Version of the Dilithium algorithm ("Dilithium3")
    pub algorithm: String,
}
