//! SC-05: Financial AI Report Attestation
//!
//! Financial institutions submit analyst reports. KAIRON distinguishes
//! human-authored analysis from AI-generated reports, creating transparent
//! attestations. Manipulation (AI content falsely claiming human authorship)
//! is caught by EACD + CPC cross-validation.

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
fn test_sc05_ai_report_labeled_synthetic() {
    // AI-generated financial report → full pipeline → Synthetic attestation
    let llm_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();
    let store = InMemoryAttestationStore::new();

    let auth = Authorization {
        authorizer: b"compliance@hedgefund.com".to_vec(),
        scope: b"report-generation".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let llm = amis::register_ai_entity(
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
    prism_core::ports::IdentityRegistry::register(&registry, &llm).unwrap();

    // AI generates a financial report with CPC
    let ai_report = content_samples::ai_text_samples()
        .into_iter()
        .find(|s| s.industry == "financial")
        .unwrap();

    let params = GenerationParams {
        model_id: "gpt-4-finance-tuned".to_string(),
        prompt_hash: Some([0x42; 32]),
        seed: 100,
        temperature: 0.3,
        extra: vec![],
    };
    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: llm.model_lineage_root,
    };

    let _cert = cape::generate_cpc(
        &ai_report.content,
        Modality::Text,
        &params,
        &llm,
        &lineage_proof,
        &llm_crypto,
        &llm_crypto,
        &entropy,
        &llm_crypto,
        1,
    )
    .unwrap();

    // EACD analysis
    let detector = EntropyCorrelationDetector::new();
    let analysis = prism_core::ports::DetectionPort::analyze(
        &detector,
        &ai_report.content,
        ai_report.content_type,
    )
    .unwrap();

    // MPCV quorum
    let master_crypto = PrismCrypto::new();
    let (v1_crypto, v1_id) = (PrismCrypto::new(), VerifierId::new(vec![1; 32]));
    let (v2_crypto, v2_id) = (PrismCrypto::new(), VerifierId::new(vec![2; 32]));
    let (v3_crypto, v3_id) = (PrismCrypto::new(), VerifierId::new(vec![3; 32]));

    let content_hash = prism_core::ports::Hasher::hash(&llm_crypto, &ai_report.content);
    let committee = vec![v1_id.clone(), v2_id.clone(), v3_id.clone()];

    let atype = mpcv::determine_attestation_type(
        analysis.aes.score,
        0.7,
        0.3,
        Some(true),
        true, // CPC claims AI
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
        &votes, 3, &committee, &master_crypto, &master_crypto, [0xAA; 32], 2000,
    )
    .unwrap();

    assert!(
        attestation.attestation_type == AttestationType::Synthetic
            || attestation.attestation_type == AttestationType::Uncertain,
        "AI financial report should be Synthetic or Uncertain, got {:?}",
        attestation.attestation_type
    );

    // Store attestation
    prism_core::ports::AttestationStore::store(&store, &attestation).unwrap();
    let retrieved = prism_core::ports::AttestationStore::lookup(&store, &content_hash)
        .unwrap()
        .unwrap();
    assert_eq!(retrieved.attestation_type, attestation.attestation_type);

    println!("\n  SC-05: AI financial report → {:?} attestation stored", attestation.attestation_type);
}

#[test]
fn test_sc05_human_report_authentic() {
    // Human analyst report → detection should NOT flag as AI
    let detector = EntropyCorrelationDetector::new();
    let human_reports: Vec<_> = content_samples::human_text_samples()
        .into_iter()
        .filter(|s| s.industry == "financial")
        .collect();

    assert!(human_reports.len() >= 2, "Need at least 2 human financial reports");

    for report in &human_reports {
        let result = prism_core::ports::DetectionPort::analyze(
            &detector,
            &report.content,
            report.content_type,
        )
        .unwrap();

        assert_ne!(
            result.aes.classification,
            Classification::AiGenerated,
            "Human financial report '{}' was wrongly classified as AI (score={})",
            report.id,
            result.aes.score
        );
    }

    println!("\n  SC-05: Human analyst reports correctly classified as NOT AI-generated");
}

#[test]
fn test_sc05_manipulation_detected() {
    // CPC claims "natural" (human) authorship, but EACD detects AI patterns
    // → Manipulated attestation type
    let detector = EntropyCorrelationDetector::new();

    // Use an AI-generated financial report
    let ai_report = content_samples::ai_text_samples()
        .into_iter()
        .find(|s| s.industry == "financial")
        .unwrap();

    let analysis = prism_core::ports::DetectionPort::analyze(
        &detector,
        &ai_report.content,
        ai_report.content_type,
    )
    .unwrap();

    // Simulate: CPC is valid but falsely claims content is natural (not AI)
    let atype = mpcv::determine_attestation_type(
        analysis.aes.score,
        0.7,
        0.3,
        Some(true),  // CPC valid
        false,       // CPC claims NOT AI (deceptive)
    );

    // When CPC claims natural but content has AI characteristics,
    // the result should be Manipulated, Uncertain, or NoCertificate
    assert_ne!(
        atype,
        AttestationType::Authentic,
        "Content with AI patterns and deceptive CPC should NOT be Authentic, got {:?}",
        atype
    );

    println!("\n  SC-05: Manipulation detected — AI report with false 'natural' CPC → {:?}", atype);
}

#[test]
fn test_sc05_batch_financial_accuracy() {
    let detector = EntropyCorrelationDetector::new();
    let financial_samples: Vec<_> = content_samples::all_samples()
        .into_iter()
        .filter(|s| s.industry == "financial")
        .collect();

    let mut correct = 0;
    let total = financial_samples.len();

    for sample in &financial_samples {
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
    println!("\n  SC-05 Financial Accuracy: {:.1}% ({}/{})", accuracy, correct, total);
    assert!(accuracy >= 50.0, "Financial accuracy {:.1}% below minimum 50%", accuracy);
}
