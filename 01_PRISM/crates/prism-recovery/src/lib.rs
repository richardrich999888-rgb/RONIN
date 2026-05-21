//! CRIB+DPRL: Content-Resilient Intrinsic Binding with Distributed Provenance Recovery.
//!
//! **Solves the Stripping Problem and Cross-Platform Provenance Decay.**
//!
//! # Problem
//!
//! C2PA metadata is stripped by nearly every consumer platform:
//! - iPhone strips C2PA on import
//! - Twitter/X strips all metadata on upload
//! - WhatsApp compresses + strips
//! - TikTok re-encodes with full metadata removal
//! - Screenshot destroys all metadata
//!
//! C2PA's proposed mitigation (centralized manifest repositories) reintroduces
//! single points of failure and doesn't solve the matching problem for modified content.
//!
//! # Solution
//!
//! CRIB computes a **dual fingerprint** at certification time:
//! 1. Perceptual hash — captures visual/auditory structure
//! 2. Quantized entropy signature — captures information-theoretic structure
//!
//! DPRL registers this fingerprint → CPC mapping in a BFT-verified DHT.
//! At any downstream point, even after ALL metadata is stripped and content
//! is re-encoded, the fingerprint can be recomputed and the original CPC recovered.
//!
//! # Resilience Requirements
//!
//! The dual fingerprint MUST survive:
//! - JPEG/WebP compression (up to 70% quality)
//! - Resize (down to 50%)
//! - Crop (up to 10% border removal)
//! - Color adjustment (brightness ±20%, contrast ±15%)
//! - Screenshot / screen capture
//! - Social media re-encoding
//!
//! The fingerprint MUST CHANGE on:
//! - Face swap
//! - Object insertion
//! - Text alteration (>10% words changed)
//! - Deep manipulation

#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod dht;
pub mod fingerprint;
pub mod recovery;
pub mod resilience;
pub mod types;

pub use dht::{DhtPort, InMemoryDht};
pub use fingerprint::{compute_fingerprint, fingerprint_distance};
pub use recovery::{RecoveryEngine, RecoveryEngineConfig};
pub use resilience::{entropy_signature, perceptual_hash_bytes};
pub use types::{
    ContentFingerprint, ContentModality, FingerprintVersion, RecoveryRecord, RecoveryResult,
    RegistrationError, RecoveryError,
};

/// Convenience: register content and get back a fingerprint.
pub fn register(
    content: &[u8],
    modality: ContentModality,
    cpc_bytes: Vec<u8>,
    creator_entity_id: [u8; 32],
    timestamp: u64,
    dht: &dyn DhtPort,
) -> Result<ContentFingerprint, RegistrationError> {
    let config = RecoveryEngineConfig::default();
    let engine = RecoveryEngine::new(config, dht);
    engine.register(content, modality, cpc_bytes, creator_entity_id, timestamp)
}

/// Convenience: attempt to recover provenance for stripped content.
pub fn recover(
    content: &[u8],
    modality: ContentModality,
    dht: &dyn DhtPort,
) -> Result<RecoveryResult, RecoveryError> {
    let config = RecoveryEngineConfig::default();
    let engine = RecoveryEngine::new(config, dht);
    engine.recover(content, modality)
}
