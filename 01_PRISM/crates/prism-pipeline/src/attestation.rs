//! Phase 2 — Attestation (CAPE Core).
//!
//! Generates Content Provenance Certificates using real Dilithium-3 signatures,
//! SHA3-256 hashing, and entropy profiling. Wraps `prism_core::cape::generate_cpc`.

use crate::ingest::NormalizedContent;
use prism_core::cape;
use prism_core::ports::{Hasher, Signer};
use prism_crypto::PrismCrypto;
use prism_entropy::PrismEntropy;
use prism_storage::InMemoryIdentityRegistry;
use prism_core::ports::{EntropyComputer, IdentityRegistry};
use prism_types::certificate::{ContentProvCertificate, GenerationParams};
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{AIEntityIdentity, EntityId, EntityType};
use prism_types::lineage::MerkleProof;

/// Attestation result containing the certificate and metadata.
#[derive(Clone, Debug)]
pub struct Attestation {
    /// The Content Provenance Certificate
    pub certificate: ContentProvCertificate,
    /// Entropy score (output entropy from profile)
    pub entropy_score: f64,
    /// Generator entity ID
    pub generator_id: EntityId,
    /// Generator public key bytes (Dilithium-3)
    pub public_key_bytes: Vec<u8>,
}

/// Errors during attestation.
#[derive(Clone, Debug)]
pub enum AttestationError {
    EntropyError(String),
    SigningError(String),
    RegistrationError(String),
}

impl std::fmt::Display for AttestationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttestationError::EntropyError(e) => write!(f, "Entropy error: {}", e),
            AttestationError::SigningError(e) => write!(f, "Signing error: {}", e),
            AttestationError::RegistrationError(e) => write!(f, "Registration error: {}", e),
        }
    }
}

/// Create an attestation for normalized content.
///
/// Generates a fresh Dilithium-3 keypair, registers the generator identity,
/// computes entropy profile, and produces a signed CPC.
pub fn create_attestation(
    content: &NormalizedContent,
) -> Result<Attestation, AttestationError> {
    let crypto = PrismCrypto::new();
    let entropy_computer = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();

    create_attestation_with_deps(content, &crypto, &entropy_computer, &registry)
}

/// Create attestation with injected dependencies (for testing and pipeline use).
pub fn create_attestation_with_deps(
    content: &NormalizedContent,
    crypto: &PrismCrypto,
    entropy_computer: &PrismEntropy,
    registry: &InMemoryIdentityRegistry,
) -> Result<Attestation, AttestationError> {
    // Compute entropy profile to get entropy score
    let profile = entropy_computer
        .compute_profile(&content.content_bytes, content.modality)
        .map_err(|e| AttestationError::EntropyError(format!("{:?}", e)))?;
    let entropy_score = profile.output_entropy;

    // Build generator identity
    let entity_id = EntityId::new(crypto.entity_id().as_bytes().to_vec());
    let pk = crypto.public_key();

    // Compute lineage root (hash of public key for single-entity lineage)
    let lineage_root = crypto.hash(&pk.0);

    let identity = AIEntityIdentity {
        entity_id: entity_id.clone(),
        entity_type: EntityType::Pipeline,
        dilithium_pk: pk.clone(),
        model_lineage_root: lineage_root,
        parent_entity: None,
        capabilities: vec![],
        authorization_chain: vec![],
        created_at: content.timestamp,
        signature: DilithiumSignature::empty(),
        issuer_signature: DilithiumSignature::empty(),
        revoked: false,
    };

    // Self-sign the identity
    let identity_bytes = entity_id.as_bytes().to_vec();
    let id_sig = crypto
        .sign(&identity_bytes)
        .map_err(|e| AttestationError::SigningError(e))?;
    let identity = AIEntityIdentity {
        signature: id_sig,
        ..identity
    };

    // Register identity
    registry
        .register(&identity)
        .map_err(|e| AttestationError::RegistrationError(e))?;

    // Build generation params
    let params = GenerationParams {
        model_id: "prism-pipeline-v1".to_string(),
        prompt_hash: None,
        seed: content.timestamp,
        temperature: 0.0,
        extra: vec![],
    };

    // Build lineage proof (single leaf = self)
    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: lineage_root,
    };

    // Generate the CPC using real CAPE logic
    let certificate = cape::generate_cpc(
        &content.content_bytes,
        content.modality,
        &params,
        &identity,
        &lineage_proof,
        crypto as &dyn Signer,
        crypto as &dyn Hasher,
        entropy_computer as &dyn EntropyComputer,
        crypto as &dyn prism_core::ports::VrfPort,
        1, // round 1
    )
    .map_err(|e| AttestationError::SigningError(format!("{:?}", e)))?;

    Ok(Attestation {
        certificate,
        entropy_score,
        generator_id: entity_id,
        public_key_bytes: pk.0.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest;

    #[test]
    fn test_create_attestation_text() {
        let content = ingest::ingest_text("Test attestation content for PRISM").unwrap();
        let attestation = create_attestation(&content).unwrap();

        assert!(attestation.entropy_score > 0.0);
        assert!(!attestation.certificate.signature.is_empty());
        assert!(!attestation.public_key_bytes.is_empty());
    }

    #[test]
    fn test_create_attestation_binary() {
        let data: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
        let content = ingest::ingest_bytes(data, prism_types::content::ContentType::Photograph).unwrap();
        let attestation = create_attestation(&content).unwrap();

        assert!(attestation.entropy_score > 0.0);
        assert!(!attestation.certificate.signature.is_empty());
    }

    #[test]
    fn test_attestation_deterministic_hash() {
        let content = ingest::ingest_text("same content").unwrap();
        let a1 = create_attestation(&content).unwrap();
        let a2 = create_attestation(&content).unwrap();

        // Same content → same content hash in certificate
        assert_eq!(
            a1.certificate.content_hash,
            a2.certificate.content_hash
        );
    }

    #[test]
    fn test_attestation_signature_not_empty() {
        let content = ingest::ingest_text("signed content").unwrap();
        let attestation = create_attestation(&content).unwrap();
        assert!(
            !attestation.certificate.signature.is_empty(),
            "CPC must be signed with real Dilithium-3"
        );
    }
}
