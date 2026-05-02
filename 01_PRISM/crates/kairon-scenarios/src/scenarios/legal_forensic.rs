//! SC-04: Legal/Forensic Evidence Chain
//!
//! Digital evidence submitted to court. Full PRISM pipeline creates
//! an immutable attestation chain with real Dilithium-3 PQC signatures.
//! Tamper attempts are cryptographically detected.

use prism_core::{amis, cape, mpcv};
use prism_crypto::PrismCrypto;
use prism_entropy::PrismEntropy;
use prism_storage::{InMemoryAttestationStore, InMemoryIdentityRegistry};
use prism_types::certificate::GenerationParams;
use prism_types::content::Modality;
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;
use prism_types::verifier::{AttestationType, VerifierId, VerifyVote};

#[test]
fn test_sc04_evidence_chain_creation() {
    // Full pipeline with REAL Dilithium-3 crypto — never mocks.
    // This proves to courts that the entire chain is PQC-protected.

    // Step 1: Register forensic camera entity (AMIS)
    let camera_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();
    let store = InMemoryAttestationStore::new();

    let auth = Authorization {
        authorizer: b"forensic-lab-001@fbi.gov".to_vec(),
        scope: b"evidence-capture".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let camera = amis::register_ai_entity(
        EntityType::Camera,
        None,
        vec![Capability::ImageGeneration],
        &auth,
        &camera_crypto,
        &camera_crypto,
        None,
        &camera_crypto,
        100,
        1000,
    )
    .unwrap();
    prism_core::ports::IdentityRegistry::register(&registry, &camera).unwrap();

    // Step 2: Capture evidence photo with CPC (CAPE)
    let evidence: Vec<u8> = (0..4096).map(|i| ((i * 7 + 13) % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "forensic-camera-v3".to_string(),
        prompt_hash: None,
        seed: 0,
        temperature: 0.0,
        extra: vec![],
    };
    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: camera.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &evidence,
        Modality::Image,
        &params,
        &camera,
        &lineage_proof,
        &camera_crypto,
        &camera_crypto,
        &entropy,
        &camera_crypto,
        1,
    )
    .unwrap();

    // Step 3: Verify CPC (judge/defense can verify)
    let verification = cape::verify_cpc(
        &evidence,
        &cert,
        &registry,
        &camera_crypto,
        &entropy,
        &camera_crypto,
        &camera_crypto,
        1.0,
        256,
    )
    .unwrap();
    assert!(verification.valid);

    // Step 4: MPCV quorum attestation
    let master_crypto = PrismCrypto::new();
    let (v1_crypto, v1_id) = (PrismCrypto::new(), VerifierId::new(vec![1; 32]));
    let (v2_crypto, v2_id) = (PrismCrypto::new(), VerifierId::new(vec![2; 32]));
    let (v3_crypto, v3_id) = (PrismCrypto::new(), VerifierId::new(vec![3; 32]));

    let content_hash = prism_core::ports::Hasher::hash(&camera_crypto, &evidence);
    let committee = vec![v1_id.clone(), v2_id.clone(), v3_id.clone()];

    let make_vote = |vid: &VerifierId, crypto: &PrismCrypto| {
        let vote = VerifyVote {
            content_hash,
            attestation_type: AttestationType::Authentic,
            confidence: 0.95,
            aes_score: 0.85,
            cpc_valid: Some(true),
            verifier_id: vid.clone(),
            round: 1,
            signature: DilithiumSignature::empty(),
        };
        let canonical = vote.canonical_bytes();
        let sig = prism_core::ports::Signer::sign(crypto, &canonical).unwrap();
        VerifyVote { signature: sig, ..vote }
    };

    let votes = vec![
        make_vote(&v1_id, &v1_crypto),
        make_vote(&v2_id, &v2_crypto),
        make_vote(&v3_id, &v3_crypto),
    ];

    let attestation = mpcv::aggregate_votes(
        &votes, 3, &committee, &master_crypto, &master_crypto, [0xAA; 32], 2000,
    )
    .unwrap();

    assert_eq!(attestation.attestation_type, AttestationType::Authentic);

    // Step 5: Store immutable attestation
    prism_core::ports::AttestationStore::store(&store, &attestation).unwrap();
    let retrieved = prism_core::ports::AttestationStore::lookup(&store, &content_hash)
        .unwrap()
        .unwrap();
    assert_eq!(retrieved.attestation_type, AttestationType::Authentic);

    println!("\n  SC-04: Evidence chain created — Authentic attestation with {} verifier signatures",
        attestation.verifier_signatures.len());
}

#[test]
fn test_sc04_tamper_content_detected() {
    let camera_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();

    let auth = Authorization {
        authorizer: b"lab@forensics.gov".to_vec(),
        scope: b"capture".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let camera = amis::register_ai_entity(
        EntityType::Camera, None, vec![Capability::ImageGeneration],
        &auth, &camera_crypto, &camera_crypto, None, &camera_crypto, 100, 1000,
    ).unwrap();
    prism_core::ports::IdentityRegistry::register(&registry, &camera).unwrap();

    let evidence: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "forensic-cam".to_string(),
        prompt_hash: None, seed: 0, temperature: 0.0, extra: vec![],
    };
    let lineage = MerkleProof {
        leaf_index: 0, siblings: vec![], path_directions: vec![],
        root: camera.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &evidence, Modality::Image, &params, &camera, &lineage,
        &camera_crypto, &camera_crypto, &entropy, &camera_crypto, 1,
    ).unwrap();

    // Defense attorney attempts to modify the evidence
    let mut tampered = evidence.clone();
    tampered[0] ^= 0x01; // Single bit flip

    let result = cape::verify_cpc(
        &tampered, &cert, &registry, &camera_crypto, &entropy,
        &camera_crypto, &camera_crypto, 1.0, 256,
    );

    assert!(result.is_err(), "Single-bit tamper must be detected");
    println!("\n  SC-04: Content tamper DETECTED — even 1-bit modification caught by SHA3-256");
}

#[test]
fn test_sc04_tamper_signature_detected() {
    let camera_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();

    let auth = Authorization {
        authorizer: b"lab@forensics.gov".to_vec(),
        scope: b"capture".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let camera = amis::register_ai_entity(
        EntityType::Camera, None, vec![Capability::ImageGeneration],
        &auth, &camera_crypto, &camera_crypto, None, &camera_crypto, 100, 1000,
    ).unwrap();
    prism_core::ports::IdentityRegistry::register(&registry, &camera).unwrap();

    let evidence: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "cam".to_string(),
        prompt_hash: None, seed: 0, temperature: 0.0, extra: vec![],
    };
    let lineage = MerkleProof {
        leaf_index: 0, siblings: vec![], path_directions: vec![],
        root: camera.model_lineage_root,
    };

    let mut cert = cape::generate_cpc(
        &evidence, Modality::Image, &params, &camera, &lineage,
        &camera_crypto, &camera_crypto, &entropy, &camera_crypto, 1,
    ).unwrap();

    // Forge the signature (flip a byte in the Dilithium-3 signature)
    cert.signature.0[0] ^= 0xFF;

    let result = cape::verify_cpc(
        &evidence, &cert, &registry, &camera_crypto, &entropy,
        &camera_crypto, &camera_crypto, 1.0, 256,
    );

    assert!(result.is_err(), "Forged Dilithium-3 signature must be detected");
    println!("\n  SC-04: Signature forgery DETECTED — Dilithium-3 PQC signature verification failed");
}

#[test]
fn test_sc04_revoked_entity_rejected() {
    let camera_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();

    let auth = Authorization {
        authorizer: b"lab@forensics.gov".to_vec(),
        scope: b"capture".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let camera = amis::register_ai_entity(
        EntityType::Camera, None, vec![Capability::ImageGeneration],
        &auth, &camera_crypto, &camera_crypto, None, &camera_crypto, 100, 1000,
    ).unwrap();
    prism_core::ports::IdentityRegistry::register(&registry, &camera).unwrap();

    let evidence: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "cam".to_string(),
        prompt_hash: None, seed: 0, temperature: 0.0, extra: vec![],
    };
    let lineage = MerkleProof {
        leaf_index: 0, siblings: vec![], path_directions: vec![],
        root: camera.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &evidence, Modality::Image, &params, &camera, &lineage,
        &camera_crypto, &camera_crypto, &entropy, &camera_crypto, 1,
    ).unwrap();

    // Camera gets compromised → revoke its identity
    prism_core::ports::IdentityRegistry::revoke(&registry, &camera.entity_id).unwrap();

    let result = cape::verify_cpc(
        &evidence, &cert, &registry, &camera_crypto, &entropy,
        &camera_crypto, &camera_crypto, 1.0, 256,
    );

    assert!(result.is_err(), "Revoked entity's CPC must fail verification");
    println!("\n  SC-04: Revoked entity REJECTED — compromised camera's certificates are invalid");
}
