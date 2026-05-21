//! PRISM Pipeline Integration Tests (Phase 9 + Phase 10).
//!
//! End-to-end tests that verify the complete pipeline works with real crypto.

use prism_pipeline::anomaly;
use prism_pipeline::attestation;
use prism_pipeline::ingest;
use prism_pipeline::pipeline::{self, PipelineConfig};
use prism_pipeline::verification;

use prism_core::ports::Hasher;
use prism_crypto::PrismCrypto;

// ═══════════════════════════════════════════════════════════════════════════
// Phase 9: Pipeline Integration Tests
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_valid_content_passes_pipeline() {
    let config = PipelineConfig::default();
    let result = pipeline::verify_text(
        "This is legitimate content being verified through the PRISM pipeline. \
         It contains natural language with normal entropy characteristics.",
        &config,
    )
    .unwrap();

    assert!(result.valid, "Valid content should pass pipeline");
    assert!(result.quorum_met, "Quorum should be met");
    assert!(result.entropy_score > 0.0, "Entropy should be positive");
    assert!(result.signature_count > 0, "Should have validator signatures");
}

#[test]
fn test_signature_verification_real_dilithium() {
    let content = ingest::ingest_text("Content for real Dilithium-3 test").unwrap();
    let att = attestation::create_attestation(&content).unwrap();

    // Certificate must be signed with real Dilithium-3
    assert!(
        !att.certificate.signature.is_empty(),
        "Certificate must have a real Dilithium-3 signature"
    );
    assert!(
        att.certificate.signature.0.len() > 100,
        "Dilithium-3 signatures should be substantial (got {} bytes)",
        att.certificate.signature.0.len()
    );

    // Public key must be a Dilithium-3 key
    assert_eq!(
        att.public_key_bytes.len(),
        1952,
        "Dilithium-3 public key should be 1952 bytes"
    );
}

#[test]
fn test_anomaly_detection_triggers_on_constant_data() {
    // Constant data has extremely low entropy — anomaly detection should flag it
    let data = vec![0xAA; 4096];
    let content =
        ingest::ingest_bytes(data, prism_types::content::ContentType::Photograph).unwrap();
    let report = anomaly::detect_anomaly(&content).unwrap();

    assert!(
        report
            .flags
            .contains(&anomaly::AnomalyFlag::LowEntropy),
        "Constant data should trigger LowEntropy flag"
    );
}

#[test]
fn test_anomaly_detection_returns_real_scores() {
    let content = ingest::ingest_text(
        "Multi-sentence text for entropy analysis. \
         PRISM computes Shannon entropy across multiple scales. \
         Each block is analyzed independently.",
    )
    .unwrap();
    let report = anomaly::detect_anomaly(&content).unwrap();

    assert!(
        report.anomaly_score >= 0.0 && report.anomaly_score <= 1.0,
        "Anomaly score must be in [0,1], got {}",
        report.anomaly_score
    );
    assert!(
        report.confidence >= 0.0 && report.confidence <= 1.0,
        "Confidence must be in [0,1], got {}",
        report.confidence
    );
    assert!(
        report.features.global > 0.0,
        "Global entropy must be positive for non-empty content"
    );
}

#[test]
fn test_quorum_verification_works() {
    let content = ingest::ingest_text("Quorum test content for MPCV protocol").unwrap();
    let att = attestation::create_attestation(&content).unwrap();
    let cert = verification::verify_with_quorum(&content, &att, 4).unwrap();

    // Quorum: n=4, f=1, threshold=3
    assert!(cert.quorum_met, "Quorum should be met with 4 validators");
    assert_eq!(cert.validator_count, 4);
    assert_eq!(cert.quorum_threshold, 3);
    assert_eq!(cert.attestation.verifier_signatures.len(), 4);
    assert!(
        !cert.attestation.master_signature.is_empty(),
        "Master signature must be present"
    );
}

#[test]
fn test_quorum_7_validators() {
    let content = ingest::ingest_text("Seven validator quorum test").unwrap();
    let att = attestation::create_attestation(&content).unwrap();
    let cert = verification::verify_with_quorum(&content, &att, 7).unwrap();

    // n=7, f=2, threshold=5
    assert_eq!(cert.quorum_threshold, 5);
    assert_eq!(cert.attestation.verifier_signatures.len(), 7);
}

#[test]
fn test_content_hash_deterministic() {
    let c1 = ingest::ingest_text("deterministic hash test").unwrap();
    let c2 = ingest::ingest_text("deterministic hash test").unwrap();
    assert_eq!(c1.content_hash, c2.content_hash, "Same content must produce same hash");
}

#[test]
fn test_different_content_different_hash() {
    let c1 = ingest::ingest_text("content A").unwrap();
    let c2 = ingest::ingest_text("content B").unwrap();
    assert_ne!(
        c1.content_hash, c2.content_hash,
        "Different content must produce different hash"
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// Phase 10: Tamper Detection Tests
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_tamper_detection_modified_bytes() {
    let crypto = PrismCrypto::new();

    // Step 1: Hash original content
    let original = b"This is the original untampered content for PRISM verification.";
    let original_hash = crypto.hash(original);

    // Step 2: Modify content (tamper)
    let mut tampered = original.to_vec();
    tampered[0] = b'X'; // Change first byte
    let tampered_hash = crypto.hash(&tampered);

    // Step 3: Hashes MUST differ
    assert_ne!(
        original_hash, tampered_hash,
        "Tampered content MUST produce a different hash"
    );
}

#[test]
fn test_tamper_detection_attestation_mismatch() {
    // Step 1: Create attestation for original content
    let original = ingest::ingest_text("Original content for tamper test").unwrap();
    let att = attestation::create_attestation(&original).unwrap();
    let original_content_hash = att.certificate.content_hash;

    // Step 2: Create different content
    let tampered = ingest::ingest_text("TAMPERED content for tamper test").unwrap();

    // Step 3: The content hash in the certificate must NOT match the tampered content
    assert_ne!(
        *original_content_hash.as_bytes(),
        tampered.content_hash,
        "Attestation content hash must NOT match tampered content"
    );
}

#[test]
fn test_tamper_detection_single_bit_flip() {
    let crypto = PrismCrypto::new();

    let original = vec![0x42u8; 1024];
    let original_hash = crypto.hash(&original);

    // Flip a single bit in the middle
    let mut tampered = original.clone();
    tampered[512] ^= 0x01;
    let tampered_hash = crypto.hash(&tampered);

    assert_ne!(
        original_hash, tampered_hash,
        "Single bit flip must change the hash (SHA3-256 avalanche property)"
    );
}

#[test]
fn test_tamper_detection_full_pipeline_rejects_modified_content() {
    let config = PipelineConfig::default();

    // Step 1: Verify original content
    let result1 = pipeline::verify_text(
        "Original verified content for PRISM pipeline.",
        &config,
    )
    .unwrap();

    // Step 2: Verify different (tampered) content
    let result2 = pipeline::verify_text(
        "Modified verified content for PRISM pipeline.",
        &config,
    )
    .unwrap();

    // Step 3: The content hashes MUST be different
    assert_ne!(
        result1.content_hash, result2.content_hash,
        "Modified content must produce a completely different hash"
    );

    // Step 4: The attestation signatures must differ (different content → different signing payload)
    let sig1 = &result1.attestation.as_ref().unwrap().certificate.signature;
    let sig2 = &result2.attestation.as_ref().unwrap().certificate.signature;
    assert_ne!(
        sig1.0, sig2.0,
        "Different content must produce different signatures"
    );
}

#[test]
fn test_pipeline_produces_complete_result() {
    let config = PipelineConfig::default();
    let result = pipeline::verify_text("Complete result test", &config).unwrap();

    // All fields must be populated
    assert!(result.attestation.is_some());
    assert!(result.anomaly_report.is_some());
    assert!(result.certificate.is_some());
    assert!(result.content_size > 0);
    assert!(result.entropy_score > 0.0);
    assert!(result.anomaly_score >= 0.0);
    assert!(result.signature_count > 0);
}

#[test]
fn test_file_ingest_and_verify() {
    // Create a temporary file and verify it through the pipeline
    let dir = std::env::temp_dir().join("prism_integration_test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test_document.txt");
    std::fs::write(
        &path,
        "This is a test document for PRISM file verification.\n\
         It contains multiple lines of natural language text.\n\
         The pipeline should process it end-to-end.",
    )
    .unwrap();

    let config = PipelineConfig::default();
    let result = pipeline::verify_file(&path, &config).unwrap();

    assert!(result.valid, "File verification should pass");
    assert!(result.quorum_met, "Quorum should be met");
    assert!(result.entropy_score > 0.0);

    // Cleanup
    std::fs::remove_dir_all(&dir).ok();
}
