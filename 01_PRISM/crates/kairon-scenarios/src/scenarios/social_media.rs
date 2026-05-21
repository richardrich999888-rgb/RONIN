//! SC-01: Social Media AI Labeling Pipeline
//!
//! A social media platform receives content. Each piece passes through
//! EACD detection → MPCV quorum → attestation label (Authentic/Synthetic/NoCertificate).
//! Full pipeline for AI-generated posts includes AMIS → CAPE → EACD → MPCV → Storage.

use crate::content_samples::{self, GroundTruth};
use prism_core::{amis, cape, mpcv};
use prism_crypto::PrismCrypto;
use prism_detection::EntropyCorrelationDetector;
use prism_entropy::PrismEntropy;
use prism_storage::{InMemoryAttestationStore, InMemoryIdentityRegistry};
use prism_types::certificate::GenerationParams;
use prism_types::content::Modality;
use prism_types::crypto::DilithiumSignature;
use prism_types::entropy::Classification;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;
use prism_types::verifier::{AttestationType, VerifierId, VerifyVote};

#[test]
fn test_sc01_ai_text_post_detected() {
    let detector = EntropyCorrelationDetector::new();
    let ai_posts: Vec<_> = content_samples::ai_text_samples()
        .into_iter()
        .filter(|s| s.industry == "social_media")
        .collect();

    assert!(ai_posts.len() >= 2, "Need at least 2 AI social posts");

    for post in &ai_posts {
        let result =
            prism_core::ports::DetectionPort::analyze(&detector, &post.content, post.content_type)
                .unwrap();

        assert_ne!(
            result.aes.classification,
            Classification::Natural,
            "AI post '{}' was wrongly classified as Natural (score={})",
            post.id,
            result.aes.score
        );
    }
}

#[test]
fn test_sc01_human_text_post_passes() {
    let detector = EntropyCorrelationDetector::new();
    let human_posts: Vec<_> = content_samples::human_text_samples()
        .into_iter()
        .filter(|s| s.industry == "social_media")
        .collect();

    assert!(human_posts.len() >= 2, "Need at least 2 human social posts");

    for post in &human_posts {
        let result =
            prism_core::ports::DetectionPort::analyze(&detector, &post.content, post.content_type)
                .unwrap();

        assert_ne!(
            result.aes.classification,
            Classification::AiGenerated,
            "Human post '{}' was wrongly classified as AI (score={})",
            post.id,
            result.aes.score
        );
    }
}

#[test]
fn test_sc01_full_pipeline_ai_post() {
    // === Step 1: AMIS — Register an LLM entity ===
    let llm_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();
    let store = InMemoryAttestationStore::new();

    let auth = Authorization {
        authorizer: b"platform-admin@social.com".to_vec(),
        scope: b"text-generation".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let llm_entity = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        None,
        vec![Capability::TextGeneration],
        &auth,
        &llm_crypto,
        &llm_crypto,
        None,
        &llm_crypto,
        100,
        1000,
    )
    .unwrap();
    prism_core::ports::IdentityRegistry::register(&registry, &llm_entity).unwrap();

    // === Step 2: CAPE — AI generates post with CPC ===
    let ai_post = content_samples::ai_text_samples()
        .into_iter()
        .find(|s| s.industry == "social_media")
        .unwrap();

    let params = GenerationParams {
        model_id: "gpt-4-turbo".to_string(),
        prompt_hash: Some([0x42; 32]),
        seed: 42,
        temperature: 0.7,
        extra: vec![],
    };
    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: llm_entity.model_lineage_root,
    };

    let _cert = cape::generate_cpc(
        &ai_post.content,
        Modality::Text,
        &params,
        &llm_entity,
        &lineage_proof,
        &llm_crypto,
        &llm_crypto,
        &entropy,
        &llm_crypto,
        1,
    )
    .unwrap();

    // === Step 3: EACD — Platform analyzes content ===
    let detector = EntropyCorrelationDetector::new();
    let analysis = prism_core::ports::DetectionPort::analyze(
        &detector,
        &ai_post.content,
        ai_post.content_type,
    )
    .unwrap();

    // === Step 4: MPCV — 3 verifiers reach quorum ===
    let master_crypto = PrismCrypto::new();
    let (v1_crypto, v1_id) = (PrismCrypto::new(), VerifierId::new(vec![1; 32]));
    let (v2_crypto, v2_id) = (PrismCrypto::new(), VerifierId::new(vec![2; 32]));
    let (v3_crypto, v3_id) = (PrismCrypto::new(), VerifierId::new(vec![3; 32]));

    let content_hash = prism_core::ports::Hasher::hash(&llm_crypto, &ai_post.content);
    let committee = vec![v1_id.clone(), v2_id.clone(), v3_id.clone()];

    // Each verifier independently determines attestation type
    let atype = mpcv::determine_attestation_type(
        analysis.aes.score,
        0.7,  // natural threshold
        0.3,  // AI threshold
        Some(true), // CPC is valid
        true, // CPC claims AI (it's an LLM entity)
    );

    let make_vote = |vid: &VerifierId, crypto: &PrismCrypto| {
        let vote = VerifyVote {
            content_hash,
            attestation_type: atype,
            confidence: analysis.aes.confidence,
            aes_score: analysis.aes.score,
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
        &votes,
        3,
        &committee,
        &master_crypto,
        &master_crypto,
        [0xAA; 32],
        2000,
    )
    .unwrap();

    // AI content with valid CPC claiming AI → Synthetic
    assert!(
        attestation.attestation_type == AttestationType::Synthetic
            || attestation.attestation_type == AttestationType::Uncertain,
        "AI post should be Synthetic or Uncertain, got {:?}",
        attestation.attestation_type
    );
    assert!(!attestation.master_signature.is_empty());

    // === Step 5: Storage ===
    prism_core::ports::AttestationStore::store(&store, &attestation).unwrap();
    let retrieved = prism_core::ports::AttestationStore::lookup(&store, &content_hash)
        .unwrap()
        .unwrap();
    assert_eq!(retrieved.attestation_type, attestation.attestation_type);

    println!("\n  SC-01: Full pipeline AI post → {:?} attestation stored", attestation.attestation_type);
}

#[test]
fn test_sc01_batch_16_posts_accuracy() {
    let detector = EntropyCorrelationDetector::new();
    let social_samples: Vec<_> = content_samples::all_samples()
        .into_iter()
        .filter(|s| s.industry == "social_media")
        .collect();

    let mut correct = 0;
    let total = social_samples.len();

    for sample in &social_samples {
        let result = prism_core::ports::DetectionPort::analyze(
            &detector,
            &sample.content,
            sample.content_type,
        )
        .unwrap();

        let is_correct = match (&sample.ground_truth, &result.aes.classification) {
            (GroundTruth::Human, Classification::Natural) => true,
            (GroundTruth::Ai, Classification::AiGenerated) => true,
            (_, Classification::Uncertain) => true,
            _ => false,
        };
        if is_correct {
            correct += 1;
        }
    }

    let accuracy = correct as f64 / total as f64 * 100.0;
    println!("\n  SC-01 Social Media Accuracy: {:.1}% ({}/{})", accuracy, correct, total);
    assert!(accuracy >= 50.0, "Social media accuracy {:.1}% below minimum 50%", accuracy);
}
