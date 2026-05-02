//! CAPE integration tests: CPC generation + verification with real crypto.

use prism_core::amis;
use prism_core::cape;
use prism_crypto::PrismCrypto;
use prism_entropy::PrismEntropy;
use prism_storage::InMemoryIdentityRegistry;
use prism_types::certificate::GenerationParams;
use prism_types::content::Modality;
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;

fn setup_generator() -> (PrismCrypto, prism_types::identity::AIEntityIdentity) {
    let crypto = PrismCrypto::new();
    let auth = Authorization {
        authorizer: b"admin".to_vec(),
        scope: b"image-gen".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let identity = amis::register_ai_entity(
        EntityType::ImageGenerationModel,
        None,
        vec![Capability::ImageGeneration],
        &auth,
        &crypto,
        &crypto,
        None,
        &crypto,
        100,
        1000,
    )
    .unwrap();

    (crypto, identity)
}

#[test]
fn test_generate_cpc_real_crypto() {
    let (crypto, identity) = setup_generator();
    let entropy = PrismEntropy::new();

    let content: Vec<u8> = (0..2048).map(|i| ((i * 7) % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "stable-diffusion-xl-1.0".to_string(),
        prompt_hash: Some([0x42; 32]),
        seed: 42,
        temperature: 0.7,
        extra: vec![],
    };

    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: identity.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &content,
        Modality::Image,
        &params,
        &identity,
        &lineage_proof,
        &crypto,  // Signer
        &crypto,  // Hasher
        &entropy, // EntropyComputer
        &crypto,  // VrfPort
        1,        // current_round
    )
    .unwrap();

    assert!(!cert.signature.is_empty());
    assert_eq!(cert.modality, Modality::Image);
    assert_eq!(cert.generator_id, identity.entity_id);
}

#[test]
fn test_generate_and_verify_cpc_round_trip() {
    let (crypto, identity) = setup_generator();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();

    // Register the identity
    prism_core::ports::IdentityRegistry::register(&registry, &identity).unwrap();

    let content: Vec<u8> = (0..2048).map(|i| ((i * 7) % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "stable-diffusion-xl-1.0".to_string(),
        prompt_hash: Some([0x42; 32]),
        seed: 42,
        temperature: 0.7,
        extra: vec![],
    };

    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: identity.model_lineage_root,
    };

    // Generate CPC
    let cert = cape::generate_cpc(
        &content,
        Modality::Image,
        &params,
        &identity,
        &lineage_proof,
        &crypto,
        &crypto,
        &entropy,
        &crypto,
        1,
    )
    .unwrap();

    // Verify CPC
    let verification = cape::verify_cpc(
        &content,
        &cert,
        &registry,
        &crypto,  // Hasher
        &entropy, // EntropyComputer
        &crypto,  // SignatureVerifier
        &crypto,  // VrfPort
        1.0,      // entropy tolerance
        256,      // phash threshold (generous for Phase 2 SHA3 hash)
    )
    .unwrap();

    assert!(verification.valid);
    assert_eq!(verification.modality, Modality::Image);
}

#[test]
fn test_verify_cpc_tampered_content_fails() {
    let (crypto, identity) = setup_generator();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();
    prism_core::ports::IdentityRegistry::register(&registry, &identity).unwrap();

    let content: Vec<u8> = (0..2048).map(|i| ((i * 7) % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "test-model".to_string(),
        prompt_hash: None,
        seed: 1,
        temperature: 1.0,
        extra: vec![],
    };

    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: identity.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &content,
        Modality::Image,
        &params,
        &identity,
        &lineage_proof,
        &crypto,
        &crypto,
        &entropy,
        &crypto,
        1,
    )
    .unwrap();

    // Tamper with content
    let tampered: Vec<u8> = (0..2048).map(|i| ((i * 11) % 256) as u8).collect();

    let result = cape::verify_cpc(
        &tampered,
        &cert,
        &registry,
        &crypto,
        &entropy,
        &crypto,
        &crypto,
        1.0,
        256,
    );

    assert!(result.is_err(), "Tampered content should fail verification");
}

#[test]
fn test_verify_cpc_revoked_generator_fails() {
    let (crypto, identity) = setup_generator();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();
    prism_core::ports::IdentityRegistry::register(&registry, &identity).unwrap();

    let content: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "test".to_string(),
        prompt_hash: None,
        seed: 1,
        temperature: 1.0,
        extra: vec![],
    };

    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: identity.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &content,
        Modality::Image,
        &params,
        &identity,
        &lineage_proof,
        &crypto,
        &crypto,
        &entropy,
        &crypto,
        1,
    )
    .unwrap();

    // Revoke the generator
    prism_core::ports::IdentityRegistry::revoke(&registry, &identity.entity_id).unwrap();

    let result = cape::verify_cpc(
        &content,
        &cert,
        &registry,
        &crypto,
        &entropy,
        &crypto,
        &crypto,
        1.0,
        256,
    );

    assert!(result.is_err(), "Revoked generator should fail verification");
}
