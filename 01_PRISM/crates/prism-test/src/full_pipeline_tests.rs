//! Full pipeline integration tests.
//!
//! Tests the complete PRISM workflow:
//! AMIS (create identity) → CAPE (generate CPC) → EACD (analyze) →
//! MPCV (collect votes) → Storage (persist attestation)

use prism_core::{amis, cape, eacd, mpcv};
use prism_crypto::PrismCrypto;
use prism_detection::{EntropyCorrelationDetector, MockDetector};
use prism_entropy::PrismEntropy;
use prism_storage::{InMemoryAttestationStore, InMemoryIdentityRegistry};
use prism_types::certificate::GenerationParams;
use prism_types::content::{ContentType, Modality};
use prism_types::crypto::DilithiumSignature;
use prism_types::entropy::Classification;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;
use prism_types::verifier::{AttestationType, VerifierId, VerifyVote};

#[test]
fn test_full_pipeline_authentic_content() {
    // === Step 1: AMIS — Register AI entity ===
    let generator_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();
    let attestation_store = InMemoryAttestationStore::new();

    let auth = Authorization {
        authorizer: b"openai-admin".to_vec(),
        scope: b"image-generation".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let generator = amis::register_ai_entity(
        EntityType::ImageGenerationModel,
        None,
        vec![Capability::ImageGeneration],
        &auth,
        &generator_crypto,
        &generator_crypto,
        None,
        &generator_crypto,
        100,
        1000,
    )
    .unwrap();

    prism_core::ports::IdentityRegistry::register(&registry, &generator).unwrap();

    // === Step 2: CAPE — Generate CPC ===
    let content: Vec<u8> = (0..4096).map(|i| ((i * 7 + 13) % 256) as u8).collect();
    let params = GenerationParams {
        model_id: "dall-e-3".to_string(),
        prompt_hash: Some([0x42; 32]),
        seed: 42,
        temperature: 0.7,
        extra: vec![],
    };

    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: generator.model_lineage_root,
    };

    let _cert = cape::generate_cpc(
        &content,
        Modality::Image,
        &params,
        &generator,
        &lineage_proof,
        &generator_crypto,
        &generator_crypto,
        &entropy,
        &generator_crypto,
        1,
    )
    .unwrap();

    // === Step 3: EACD — Analyze content ===
    let features = eacd::compute_entropy_features(&content, Modality::Image);
    assert!(features.global > 0.0);

    // Use heuristic detector
    let detector = EntropyCorrelationDetector::new();
    let analysis = prism_core::ports::DetectionPort::analyze(
        &detector,
        &content,
        ContentType::AiGeneratedImage,
    )
    .unwrap();
    assert!(analysis.aes.score >= 0.0 && analysis.aes.score <= 1.0);

    // === Step 4: MPCV — Collect votes and produce attestation ===
    let master_crypto = PrismCrypto::new();
    let (v1_crypto, v1_id) = (PrismCrypto::new(), VerifierId::new(vec![1; 32]));
    let (v2_crypto, v2_id) = (PrismCrypto::new(), VerifierId::new(vec![2; 32]));
    let (v3_crypto, v3_id) = (PrismCrypto::new(), VerifierId::new(vec![3; 32]));

    let content_hash =
        prism_core::ports::Hasher::hash(&generator_crypto, &content);

    let committee = vec![v1_id.clone(), v2_id.clone(), v3_id.clone()];

    let make_vote = |vid: &VerifierId, crypto: &PrismCrypto, atype: AttestationType| {
        let vote = VerifyVote {
            content_hash,
            attestation_type: atype,
            confidence: 0.9,
            aes_score: analysis.aes.score,
            cpc_valid: Some(true),
            verifier_id: vid.clone(),
            round: 1,
            signature: DilithiumSignature::empty(),
        };
        let canonical = vote.canonical_bytes();
        let sig = prism_core::ports::Signer::sign(crypto, &canonical).unwrap();
        VerifyVote {
            signature: sig,
            ..vote
        }
    };

    let votes = vec![
        make_vote(&v1_id, &v1_crypto, AttestationType::Authentic),
        make_vote(&v2_id, &v2_crypto, AttestationType::Authentic),
        make_vote(&v3_id, &v3_crypto, AttestationType::Authentic),
    ];

    let attestation = mpcv::aggregate_votes(
        &votes,
        3,
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32],
        2000,
    )
    .unwrap();

    assert_eq!(attestation.attestation_type, AttestationType::Authentic);
    assert!(!attestation.master_signature.is_empty());

    // === Step 5: Storage — Persist attestation ===
    prism_core::ports::AttestationStore::store(&attestation_store, &attestation).unwrap();
    let retrieved = prism_core::ports::AttestationStore::lookup(
        &attestation_store,
        &content_hash,
    )
    .unwrap();

    assert!(retrieved.is_some());
    assert_eq!(
        retrieved.unwrap().attestation_type,
        AttestationType::Authentic
    );
}

#[test]
fn test_full_pipeline_ai_generated_detection() {
    // Use MockDetector to simulate AI detection
    let detector = MockDetector::new(0.15, Classification::AiGenerated);

    let content = b"This is some AI-generated content for testing purposes.";
    let result = prism_core::ports::DetectionPort::analyze(
        &detector,
        content,
        ContentType::AiGeneratedText,
    )
    .unwrap();

    assert_eq!(result.aes.classification, Classification::AiGenerated);
    assert!(result.aes.score < 0.3);
}

#[test]
fn test_storage_round_trip_attestation() {
    let store = InMemoryAttestationStore::new();
    let crypto = PrismCrypto::new();

    // Create and store a synthetic attestation
    let v1_id = VerifierId::new(vec![1; 32]);
    let content_hash = [0x42; 32];

    let vote = VerifyVote {
        content_hash,
        attestation_type: AttestationType::Synthetic,
        confidence: 0.8,
        aes_score: 0.2,
        cpc_valid: Some(true),
        verifier_id: v1_id.clone(),
        round: 1,
        signature: DilithiumSignature::empty(),
    };
    let canonical = vote.canonical_bytes();
    let sig = prism_core::ports::Signer::sign(&crypto, &canonical).unwrap();
    let signed_vote = VerifyVote {
        signature: sig,
        ..vote
    };

    let attestation = mpcv::aggregate_votes(
        &[signed_vote],
        1,
        &[v1_id],
        &crypto,
        &crypto,
        [0xBB; 32],
        3000,
    )
    .unwrap();

    prism_core::ports::AttestationStore::store(&store, &attestation).unwrap();
    let found = prism_core::ports::AttestationStore::lookup(&store, &content_hash)
        .unwrap()
        .unwrap();

    assert_eq!(found.attestation_type, AttestationType::Synthetic);
    assert_eq!(found.content_hash, content_hash);
}
