//! Content Provenance Certificate types for PRISM CAPE mechanism.
//!
//! A CPC cryptographically binds content to its generation process and
//! the creator's identity. Generated at content creation time.

use crate::content::{ContentHash, Modality};
use crate::crypto::{DilithiumSignature, Hash256, PerceptualHash, VrfProof};
use crate::entropy::EntropyProfile;
use crate::identity::{EntityId, EntityType};
use crate::lineage::MerkleProof;

/// Current CPC format version.
pub const CPC_VERSION: u32 = 1;

/// VRF-based timestamp that prevents backdating.
///
/// The timestamp is a verifiable function of the current round and the
/// generator's key, not just a claimed wall-clock time.
#[derive(Clone, Debug, PartialEq)]
pub struct VrfTimestamp {
    /// The round number this timestamp corresponds to
    pub round: u64,
    /// The VRF proof (verifiable against generator's public key)
    pub vrf_proof: VrfProof,
    /// Wall-clock timestamp (informational, not trusted — VRF proof is authoritative)
    pub wall_clock_ms: u64,
}

/// Parameters used to generate content (hashed for privacy, not stored directly).
#[derive(Clone, Debug, PartialEq)]
pub struct GenerationParams {
    /// Model identifier (e.g., "stable-diffusion-xl-1.0")
    pub model_id: String,
    /// Prompt hash (for text/image generation)
    pub prompt_hash: Option<Hash256>,
    /// Random seed used for generation
    pub seed: u64,
    /// Temperature or equivalent stochasticity parameter
    pub temperature: f64,
    /// Additional generation parameters
    pub extra: Vec<(String, Vec<u8>)>,
}

impl GenerationParams {
    /// Serializes to canonical bytes for hashing.
    ///
    /// Format: model_id_len (u32 BE) || model_id || prompt_hash_flag
    ///         || [prompt_hash] || seed (u64 BE) || temperature (f64 BE)
    ///         || extra_count (u32 BE) || [key_len || key || val_len || val]*
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Model ID
        buf.extend_from_slice(&(self.model_id.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.model_id.as_bytes());

        // Prompt hash (optional)
        match &self.prompt_hash {
            None => buf.push(0x00),
            Some(hash) => {
                buf.push(0x01);
                buf.extend_from_slice(hash);
            }
        }

        // Seed
        buf.extend_from_slice(&self.seed.to_be_bytes());

        // Temperature
        buf.extend_from_slice(&self.temperature.to_be_bytes());

        // Extra params
        buf.extend_from_slice(&(self.extra.len() as u32).to_be_bytes());
        for (key, val) in &self.extra {
            buf.extend_from_slice(&(key.len() as u32).to_be_bytes());
            buf.extend_from_slice(key.as_bytes());
            buf.extend_from_slice(&(val.len() as u32).to_be_bytes());
            buf.extend_from_slice(val);
        }

        buf
    }
}

/// Content Provenance Certificate (CPC) — the core CAPE output.
///
/// Generated at content creation time by the creating entity (AI model, camera, tool).
/// Cryptographically binds: content hash + entropy profile + generator identity +
/// generation parameters + VRF timestamp + modality + lineage proof.
///
/// Signed with Dilithium-3 by the generator's identity key.
#[derive(Clone, Debug, PartialEq)]
pub struct ContentProvCertificate {
    /// CPC format version
    pub version: u32,
    /// SHA3-256 hash of the raw content
    pub content_hash: ContentHash,
    /// Multi-scale entropy profile of the content
    pub entropy_profile: EntropyProfile,
    /// Modality-specific perceptual hash
    pub perceptual_hash: PerceptualHash,
    /// Entity ID of the content generator
    pub generator_id: EntityId,
    /// Type of the generating entity
    pub generator_type: EntityType,
    /// SHA3-256 hash of generation parameters
    pub params_hash: Hash256,
    /// VRF-based verifiable timestamp
    pub vrf_timestamp: VrfTimestamp,
    /// Content modality
    pub modality: Modality,
    /// Merkle proof of generator's model lineage
    pub lineage_proof: MerkleProof,
    /// Dilithium-3 signature over the certificate
    pub signature: DilithiumSignature,
}

impl ContentProvCertificate {
    /// Serializes the certificate to canonical bytes for signing.
    ///
    /// Includes ALL fields except the signature itself. Deterministic ordering.
    /// Format: version (u32 BE) || content_hash (32 bytes) || entropy fields
    ///         || phash || generator fields || params_hash || vrf_timestamp
    ///         || modality || lineage_proof_root
    pub fn canonical_signable_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Version
        buf.extend_from_slice(&self.version.to_be_bytes());

        // Content hash
        buf.extend_from_slice(self.content_hash.as_bytes());

        // Entropy profile — deterministic field order
        buf.extend_from_slice(&self.entropy_profile.output_entropy.to_be_bytes());
        buf.extend_from_slice(&self.entropy_profile.spectral_entropy.to_be_bytes());
        write_optional_f64(&mut buf, self.entropy_profile.spatial_entropy);
        write_optional_f64(&mut buf, self.entropy_profile.temporal_entropy);
        buf.extend_from_slice(&self.entropy_profile.noise_residual_entropy.to_be_bytes());
        write_optional_f64(&mut buf, self.entropy_profile.color_cross_entropy);
        write_optional_f64(&mut buf, self.entropy_profile.token_entropy);
        buf.extend_from_slice(&self.entropy_profile.process_entropy_bounds.0.to_be_bytes());
        buf.extend_from_slice(&self.entropy_profile.process_entropy_bounds.1.to_be_bytes());

        // Perceptual hash
        buf.extend_from_slice(&(self.perceptual_hash.0.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.perceptual_hash.0);

        // Generator identity
        buf.extend_from_slice(&(self.generator_id.0.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.generator_id.0);
        buf.push(self.generator_type.type_tag());

        // Params hash
        buf.extend_from_slice(&self.params_hash);

        // VRF timestamp
        buf.extend_from_slice(&self.vrf_timestamp.round.to_be_bytes());
        buf.extend_from_slice(&(self.vrf_timestamp.vrf_proof.0.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.vrf_timestamp.vrf_proof.0);
        buf.extend_from_slice(&self.vrf_timestamp.wall_clock_ms.to_be_bytes());

        // Modality
        buf.push(match self.modality {
            Modality::Image => 0x00,
            Modality::Video => 0x01,
            Modality::Audio => 0x02,
            Modality::Text => 0x03,
        });

        // Lineage proof root
        buf.extend_from_slice(&self.lineage_proof.root);

        buf
    }
}

/// Helper: write an optional f64 to a buffer.
/// Format: 0x00 (absent) or 0x01 || f64 (8 bytes BE)
fn write_optional_f64(buf: &mut Vec<u8>, val: Option<f64>) {
    match val {
        None => buf.push(0x00),
        Some(v) => {
            buf.push(0x01);
            buf.extend_from_slice(&v.to_be_bytes());
        }
    }
}

/// Result of successfully verifying a CPC.
#[derive(Clone, Debug, PartialEq)]
pub struct CPCVerification {
    /// Whether the CPC is valid
    pub valid: bool,
    /// Entity ID of the generator
    pub generator_id: EntityId,
    /// Type of the generator
    pub generator_type: EntityType,
    /// Content hash from the certificate
    pub content_hash: ContentHash,
    /// VRF timestamp from the certificate
    pub timestamp: VrfTimestamp,
    /// Content modality from the certificate
    pub modality: Modality,
}

/// Errors that can occur during CPC generation or verification.
#[derive(Clone, Debug, PartialEq)]
pub enum CPCError {
    /// Content is empty (zero bytes)
    EmptyContent,
    /// Content hash doesn't match the provided content
    ContentHashMismatch,
    /// Generator entity not found in identity registry
    GeneratorNotFound(EntityId),
    /// Generator entity has been revoked
    GeneratorRevoked,
    /// Recomputed entropy profile doesn't match certificate
    EntropyProfileMismatch,
    /// Perceptual hash differs beyond threshold
    PerceptualHashMismatch {
        /// Computed Hamming distance
        distance: u32,
        /// Maximum allowed distance
        threshold: u32,
    },
    /// VRF timestamp is invalid
    InvalidTimestamp,
    /// Model lineage proof is invalid
    InvalidLineageProof,
    /// Dilithium-3 signature verification failed
    InvalidSignature,
    /// Entropy computation failed
    EntropyComputationFailed(String),
    /// Signing operation failed
    SigningFailed(String),
    /// Identity registry lookup failed
    RegistryError(String),
}
