//! BM-05: End-to-End Scalability
//!
//! Full pipeline (AMIS -> CAPE -> EACD -> MPCV -> Storage) at varying scales.
//! Measures aggregate throughput and verifies linear scaling.

use prism_core::{amis, cape, mpcv};
use prism_crypto::PrismCrypto;
use prism_detection::EntropyCorrelationDetector;
use prism_entropy::PrismEntropy;
use prism_storage::{InMemoryAttestationStore, InMemoryIdentityRegistry};
use prism_types::certificate::GenerationParams;
use prism_types::content::Modality;
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;
use prism_types::verifier::{VerifierId, VerifyVote};
use std::time::Instant;

/// Run the full E2E pipeline for `count` items and return (elapsed_secs, throughput).
fn run_e2e_pipeline(count: usize) -> (f64, f64) {
    let llm_crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();
    let registry = InMemoryIdentityRegistry::new();
    let store = InMemoryAttestationStore::new();
    let detector = EntropyCorrelationDetector::new();

    // AMIS: register entity once
    let auth = Authorization {
        authorizer: b"bench@kairon.dev".to_vec(),
        scope: b"e2e-bench".to_vec(),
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

    // Setup verifiers (3-node committee)
    let master_crypto = PrismCrypto::new();
    let v1_crypto = PrismCrypto::new();
    let v2_crypto = PrismCrypto::new();
    let v3_crypto = PrismCrypto::new();
    let v1_id = VerifierId::new(vec![1; 32]);
    let v2_id = VerifierId::new(vec![2; 32]);
    let v3_id = VerifierId::new(vec![3; 32]);
    let committee = vec![v1_id.clone(), v2_id.clone(), v3_id.clone()];

    let lineage = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: llm.model_lineage_root,
    };

    let start = Instant::now();

    for i in 0..count {
        // Generate unique content for each iteration
        let content: Vec<u8> = (0..512)
            .map(|j| ((i * 7 + j * 13 + 42) % 256) as u8)
            .collect();

        // CAPE: generate CPC
        let params = GenerationParams {
            model_id: "bench-llm".to_string(),
            prompt_hash: Some([i as u8; 32]),
            seed: i as u64,
            temperature: 0.7,
            extra: vec![],
        };
        let _cert = cape::generate_cpc(
            &content,
            Modality::Text,
            &params,
            &llm,
            &lineage,
            &llm_crypto,
            &llm_crypto,
            &entropy,
            &llm_crypto,
            1,
        )
        .unwrap();

        // EACD: analyze content
        let analysis = prism_core::ports::DetectionPort::analyze(
            &detector,
            &content,
            prism_types::content::ContentType::AiGeneratedText,
        )
        .unwrap();

        // MPCV: quorum vote
        let content_hash = prism_core::ports::Hasher::hash(&llm_crypto, &content);

        let atype = mpcv::determine_attestation_type(
            analysis.aes.score,
            0.7,
            0.3,
            Some(true),
            true,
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
            VerifyVote {
                signature: sig,
                ..vote
            }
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

        // Storage: persist attestation
        prism_core::ports::AttestationStore::store(&store, &attestation).unwrap();
    }

    let elapsed = start.elapsed().as_secs_f64();
    let throughput = count as f64 / elapsed;
    (elapsed, throughput)
}

#[test]
fn test_bm05_e2e_pipeline_10() {
    let (elapsed, throughput) = run_e2e_pipeline(10);
    println!(
        "\n  BM-05: E2E Pipeline x10: {:.3}s ({:.0} items/sec)",
        elapsed, throughput
    );
    assert!(throughput > 1.0, "E2E throughput too low: {:.1}/sec", throughput);
}

#[test]
fn test_bm05_e2e_pipeline_100() {
    let (elapsed, throughput) = run_e2e_pipeline(100);
    println!(
        "\n  BM-05: E2E Pipeline x100: {:.3}s ({:.0} items/sec)",
        elapsed, throughput
    );
    assert!(throughput > 1.0, "E2E throughput too low: {:.1}/sec", throughput);
}

#[test]
fn test_bm05_e2e_pipeline_500() {
    let (elapsed, throughput) = run_e2e_pipeline(500);
    println!(
        "\n  BM-05: E2E Pipeline x500: {:.3}s ({:.0} items/sec)",
        elapsed, throughput
    );
    assert!(throughput > 1.0, "E2E throughput too low: {:.1}/sec", throughput);
}

#[test]
fn test_bm05_scaling_linearity() {
    // Verify that throughput doesn't degrade significantly at scale
    let (_, tp_10) = run_e2e_pipeline(10);
    let (_, tp_100) = run_e2e_pipeline(100);

    // Throughput at 100 items should be at least 50% of throughput at 10
    // (accounting for cache warming and OS scheduling)
    let ratio = tp_100 / tp_10;

    println!("\n  BM-05: Scaling Linearity Check");
    println!("  10 items:  {:.0} items/sec", tp_10);
    println!("  100 items: {:.0} items/sec", tp_100);
    println!("  Ratio:     {:.2}x", ratio);

    assert!(
        ratio > 0.5,
        "Throughput degraded too much at scale: ratio={:.2}",
        ratio
    );
}
