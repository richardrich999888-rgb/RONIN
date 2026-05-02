//! Port trait definitions for PRISM hexagonal architecture.
//!
//! All external capabilities (crypto, storage, detection, networking) are
//! accessed through these trait interfaces. Core logic NEVER imports external
//! crates — everything is injected via these ports.
//!
//! This enforces RULE 7: prism-core depends ONLY on prism-types.

use prism_types::certificate::CPCError;
use prism_types::content::{ContentHash, ContentType, Modality};
use prism_types::crypto::{
    DilithiumPublicKey, DilithiumSignature, Hash256, PerceptualHash, VrfOutput, VrfProof,
};
use prism_types::entropy::{AuthenticityEntropyScore, EntropyFeatures, EntropyProfile};
use prism_types::identity::EntityId;

// ═══════════════════════════════════════════════════════════════════════════
// Cryptographic Ports
// ═══════════════════════════════════════════════════════════════════════════

/// Port for Dilithium-3 digital signature operations.
///
/// Implementations: real Dilithium-3 (prism-crypto), mock (tests).
pub trait Signer {
    /// Signs a message with the local entity's Dilithium-3 private key.
    fn sign(&self, message: &[u8]) -> Result<DilithiumSignature, String>;
}

/// Port for Dilithium-3 signature verification.
///
/// Separated from Signer because verification only needs the public key,
/// while signing needs the private key (different trust boundaries).
pub trait SignatureVerifier {
    /// Verifies a Dilithium-3 signature against a public key.
    fn verify(
        &self,
        pk: &DilithiumPublicKey,
        message: &[u8],
        signature: &DilithiumSignature,
    ) -> Result<bool, String>;
}

/// Port for cryptographic hashing (SHA3-256).
pub trait Hasher {
    /// Computes SHA3-256 hash of arbitrary data.
    fn hash(&self, data: &[u8]) -> Hash256;
}

/// Port for Dilithium-3 keypair generation.
pub trait KeyGenerator {
    /// Generates a fresh Dilithium-3 keypair.
    ///
    /// Returns (public_key, private_key_handle). The private key is opaque —
    /// signing is done through the Signer port associated with the generated key.
    fn generate_dilithium_keypair(&self) -> Result<(DilithiumPublicKey, Vec<u8>), String>;
}

/// Port for Verifiable Random Function operations.
///
/// Used for committee selection and VRF-based timestamps.
pub trait VrfPort {
    /// Computes a VRF output and proof for the given seed.
    fn compute(&self, seed: &[u8]) -> Result<(VrfOutput, VrfProof), String>;

    /// Verifies a VRF proof against a public key and seed.
    fn verify(
        &self,
        pk: &DilithiumPublicKey,
        seed: &[u8],
        proof: &VrfProof,
    ) -> Result<Option<VrfOutput>, String>;
}

// ═══════════════════════════════════════════════════════════════════════════
// Content Analysis Ports
// ═══════════════════════════════════════════════════════════════════════════

/// Port for entropy computation on content.
///
/// Implementations: Rust-native (images), Python bridge via gRPC (Phase 3+).
pub trait EntropyComputer {
    /// Computes the full entropy profile for content.
    ///
    /// Used during CPC generation (CAPE) and content analysis (EACD).
    fn compute_profile(
        &self,
        content: &[u8],
        modality: Modality,
    ) -> Result<EntropyProfile, CPCError>;

    /// Computes a modality-specific perceptual hash.
    ///
    /// The hash survives reasonable transforms (compression, resize) while
    /// changing if content is materially altered.
    fn perceptual_hash(
        &self,
        content: &[u8],
        modality: Modality,
    ) -> Result<PerceptualHash, CPCError>;
}

/// Result from the detection service (Python EACD models).
#[derive(Clone, Debug)]
pub struct AnalysisResult {
    /// Authenticity entropy score from detection models
    pub aes: AuthenticityEntropyScore,
    /// Raw entropy features
    pub features: EntropyFeatures,
    /// Content hash that was analyzed
    pub content_hash: ContentHash,
}

/// Port for the EACD detection service (Python process via gRPC).
///
/// This is the SLST boundary: the detection service CANNOT access private keys,
/// sign attestations, modify quorum thresholds, or communicate with other verifiers.
pub trait DetectionPort {
    /// Analyzes content and returns an authenticity entropy score.
    fn analyze(&self, content: &[u8], content_type: ContentType) -> Result<AnalysisResult, String>;

    /// Checks if the detection service is healthy.
    fn health_check(&self) -> Result<bool, String>;
}

// ═══════════════════════════════════════════════════════════════════════════
// Identity Registry Port
// ═══════════════════════════════════════════════════════════════════════════

/// Port for the AI entity identity registry.
///
/// Stores and retrieves AI entity identities. Implementations:
/// in-memory (tests), RocksDB (production).
pub trait IdentityRegistry {
    /// Looks up an AI entity by its ID.
    fn lookup(
        &self,
        entity_id: &EntityId,
    ) -> Result<prism_types::identity::AIEntityIdentity, String>;

    /// Registers a new AI entity identity.
    fn register(&self, identity: &prism_types::identity::AIEntityIdentity) -> Result<(), String>;

    /// Revokes an AI entity identity.
    fn revoke(&self, entity_id: &EntityId) -> Result<(), String>;
}

// ═══════════════════════════════════════════════════════════════════════════
// Storage Port
// ═══════════════════════════════════════════════════════════════════════════

/// Port for persistent attestation storage.
pub trait AttestationStore {
    /// Stores a content attestation.
    fn store(
        &self,
        attestation: &prism_types::attestation::ContentAttestation,
    ) -> Result<(), String>;

    /// Retrieves an attestation by content hash.
    fn lookup(
        &self,
        content_hash: &Hash256,
    ) -> Result<Option<prism_types::attestation::ContentAttestation>, String>;
}
