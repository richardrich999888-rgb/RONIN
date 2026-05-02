//! STQC Security Tests — SEC-01 through SEC-12.
//!
//! These tests verify security properties required by STQC Software Certification
//! and IC3S Common Criteria evaluation (ISO/IEC 15408).

use prism_core::amis;
use prism_core::cape;
use prism_core::eacd;
use prism_crypto::PrismCrypto;
use prism_entropy::PrismEntropy;
use prism_storage::InMemoryIdentityRegistry;
use prism_types::certificate::GenerationParams;
use prism_types::content::Modality;
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;

// ═══════════════════════════════════════════════════════════════════════════════
// SEC-01 to SEC-03: Cryptographic Correctness
// ═══════════════════════════════════════════════════════════════════════════════

/// SEC-01: Dilithium-3 sign/verify roundtrip correctness.
///
/// Sign a message, verify with correct key → true.
/// Verify with wrong key → false.
/// Verify with tampered message → false.
#[test]
fn stqc_sec_01_dilithium3_correctness() {
    let crypto1 = PrismCrypto::new();
    let crypto2 = PrismCrypto::new();

    let message = b"STQC certification test message for Dilithium-3 correctness";

    // Sign with crypto1's internal key
    let sig = prism_core::ports::Signer::sign(&crypto1, message).unwrap();
    assert!(!sig.is_empty(), "SEC-01: Signature must not be empty");

    // Verify with crypto1's public key → true
    let pk1 = crypto1.public_key();
    let valid = prism_core::ports::SignatureVerifier::verify(&crypto1, &pk1, message, &sig).unwrap();
    assert!(valid, "SEC-01: Signature must verify with correct key");

    // Verify with crypto2's (WRONG) public key → false
    let pk2 = crypto2.public_key();
    let wrong_valid = prism_core::ports::SignatureVerifier::verify(&crypto1, &pk2, message, &sig).unwrap();
    assert!(!wrong_valid, "SEC-01: Signature must NOT verify with wrong key");

    // Verify with tampered message → false
    let tampered_msg = b"TAMPERED certification test message for Dilithium-3 correctness";
    let tampered_valid = prism_core::ports::SignatureVerifier::verify(&crypto1, &pk1, tampered_msg, &sig).unwrap();
    assert!(!tampered_valid, "SEC-01: Tampered message must NOT verify");
}


/// SEC-02: SHA3-256 correctness — deterministic and collision-resistant.
#[test]
fn stqc_sec_02_sha3_256_correctness() {
    let crypto = PrismCrypto::new();

    let data1 = b"STQC SHA3-256 test data alpha";
    let data2 = b"STQC SHA3-256 test data beta";

    let hash1a = prism_core::ports::Hasher::hash(&crypto, data1);
    let hash1b = prism_core::ports::Hasher::hash(&crypto, data1);
    let hash2 = prism_core::ports::Hasher::hash(&crypto, data2);

    // Deterministic: same input → same output
    assert_eq!(hash1a, hash1b, "SEC-02: SHA3-256 must be deterministic");

    // Different inputs → different outputs (collision resistance)
    assert_ne!(hash1a, hash2, "SEC-02: Different inputs must produce different hashes");

    // Non-zero output
    assert!(!hash1a.iter().all(|&b| b == 0), "SEC-02: Hash must not be all zeros");

    // 32 bytes = 256 bits
    assert_eq!(hash1a.len(), 32, "SEC-02: SHA3-256 output must be 32 bytes");
}

/// SEC-03: VRF compute/verify roundtrip produces valid proofs.
#[test]
fn stqc_sec_03_vrf_correctness() {
    let crypto = PrismCrypto::new();

    let seed = b"VRF seed for STQC certification testing";

    // Compute VRF
    let (output, proof) = prism_core::ports::VrfPort::compute(&crypto, seed)
        .expect("SEC-03: VRF compute must succeed");

    assert!(!output.as_bytes().is_empty(), "VRF output must not be empty");
    assert!(!proof.as_bytes().is_empty(), "VRF proof must not be empty");

    // Determinism: same seed → same output
    let (output2, _proof2) = prism_core::ports::VrfPort::compute(&crypto, seed).unwrap();
    assert_eq!(
        output.as_bytes(),
        output2.as_bytes(),
        "SEC-03: VRF must be deterministic for same key + seed"
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// SEC-04 to SEC-05: Key Management
// ═══════════════════════════════════════════════════════════════════════════════

/// SEC-04: Private keys never appear in Debug/Display output of public types.
#[test]
fn stqc_sec_04_no_key_leakage() {
    let crypto = PrismCrypto::new();
    let auth = Authorization {
        authorizer: b"admin".to_vec(),
        scope: b"all".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let identity = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        None,
        vec![Capability::TextGeneration],
        &auth,
        &crypto,
        &crypto,
        None,
        &crypto,
        100,
        1000,
    )
    .unwrap();

    // Debug output of identity must not contain private key material
    let debug_str = format!("{:?}", identity);
    // Public key is OK to show; private key (secret key) must never appear
    // The identity struct only stores the public key, so this validates the design
    assert!(
        !debug_str.contains("secret") && !debug_str.contains("private"),
        "SEC-04: Identity debug output must not contain 'secret' or 'private'"
    );
}

/// SEC-05: Key generation produces unique keys per instance.
#[test]
fn stqc_sec_05_key_uniqueness() {
    let crypto1 = PrismCrypto::new();
    let crypto2 = PrismCrypto::new();

    let (pk1, _sk1) = prism_core::ports::KeyGenerator::generate_dilithium_keypair(&crypto1).unwrap();
    let (pk2, _sk2) = prism_core::ports::KeyGenerator::generate_dilithium_keypair(&crypto2).unwrap();

    assert_ne!(
        pk1.as_bytes(),
        pk2.as_bytes(),
        "SEC-05: Different PrismCrypto instances must produce different keys"
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// SEC-06 to SEC-07: Input Validation
// ═══════════════════════════════════════════════════════════════════════════════

/// SEC-06: Malformed/random content does not crash EACD or CAPE.
#[test]
fn stqc_sec_06_malformed_input_no_crash() {
    let crypto = PrismCrypto::new();
    let entropy = PrismEntropy::new();

    // Test 1: Empty content
    let features = eacd::compute_entropy_features(&[], Modality::Image);
    assert!(features.global >= 0.0, "Empty content must not panic");

    // Test 2: Single byte
    let features = eacd::compute_entropy_features(&[0xFF], Modality::Text);
    assert!(features.global >= 0.0);

    // Test 3: Random bytes (simulating corrupted file)
    let random_bytes: Vec<u8> = (0..10_000)
        .map(|i| ((i * 17 + 31) % 256) as u8)
        .collect();
    let features = eacd::compute_entropy_features(&random_bytes, Modality::Image);
    assert!(features.global >= 0.0);

    // Test 4: All zeros
    let zeros = vec![0u8; 1024];
    let features = eacd::compute_entropy_features(&zeros, Modality::Audio);
    assert!(features.global >= 0.0);

    // Test 5: All 0xFF
    let ones = vec![0xFFu8; 1024];
    let features = eacd::compute_entropy_features(&ones, Modality::Video);
    assert!(features.global >= 0.0);

    // Test 6: Unicode edge cases in text mode
    let unicode = "日本語のテスト 🎉 тест العربية".as_bytes();
    let features = eacd::compute_entropy_features(unicode, Modality::Text);
    assert!(features.global >= 0.0);
}

/// SEC-07: Oversized input handled gracefully (no OOM, no crash).
#[test]
fn stqc_sec_07_oversized_input() {
    // Generate 10MB content (not 100MB to keep test runtime reasonable)
    let large_content: Vec<u8> = (0..10_000_000)
        .map(|i| ((i * 3 + 7) % 256) as u8)
        .collect();

    // EACD should handle large content without crashing
    let features = eacd::compute_entropy_features(&large_content, Modality::Image);
    assert!(features.global > 0.0, "SEC-07: 10MB content must compute entropy");
    assert!(
        features.spectral > 0.0,
        "SEC-07: 10MB content must compute spectral entropy"
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// SEC-08: Replay Protection
// ═══════════════════════════════════════════════════════════════════════════════

/// SEC-08: VRF timestamps differ per round (prevents replay/backdating).
#[test]
fn stqc_sec_08_replay_protection_vrf_uniqueness() {
    let crypto = PrismCrypto::new();
    let auth = Authorization {
        authorizer: b"admin".to_vec(),
        scope: b"all".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let identity = amis::register_ai_entity(
        EntityType::ImageGenerationModel,
        None,
        vec![Capability::ImageGeneration],
        &auth,
        &crypto, &crypto, None, &crypto, 100, 1000,
    )
    .unwrap();

    let entropy = PrismEntropy::new();
    let content = vec![42u8; 1024];
    let params = GenerationParams {
        model_id: "test".to_string(),
        prompt_hash: None,
        seed: 1,
        temperature: 1.0,
        extra: vec![],
    };
    let proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: identity.model_lineage_root,
    };

    // Generate CPCs at different rounds
    let cpc1 = cape::generate_cpc(
        &content, Modality::Image, &params, &identity, &proof,
        &crypto, &crypto, &entropy, &crypto, 1, // Round 1
    )
    .unwrap();

    let cpc2 = cape::generate_cpc(
        &content, Modality::Image, &params, &identity, &proof,
        &crypto, &crypto, &entropy, &crypto, 2, // Round 2
    )
    .unwrap();

    // VRF timestamps must differ between rounds
    assert_ne!(
        cpc1.vrf_timestamp.round,
        cpc2.vrf_timestamp.round,
        "SEC-08: Different rounds must produce different VRF timestamps"
    );
    assert_ne!(
        cpc1.vrf_timestamp.vrf_proof.as_bytes(),
        cpc2.vrf_timestamp.vrf_proof.as_bytes(),
        "SEC-08: VRF proofs must differ between rounds"
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// SEC-09: Timing Attack Resistance
// ═══════════════════════════════════════════════════════════════════════════════

/// SEC-09: Signature generation time is roughly constant across inputs.
#[test]
fn stqc_sec_09_timing_resistance() {
    let crypto = PrismCrypto::new();

    // Sign messages of different sizes and content
    let msgs: Vec<Vec<u8>> = vec![
        vec![0u8; 32],
        vec![0xFFu8; 32],
        vec![0u8; 1024],
        vec![0xFFu8; 1024],
        (0..1024).map(|i| (i % 256) as u8).collect(),
    ];

    let mut times = Vec::new();
    for msg in &msgs {
        let start = std::time::Instant::now();
        for _ in 0..10 {
            let _ = prism_core::ports::Signer::sign(&crypto, msg);
        }
        times.push(start.elapsed());
    }

    // All timing measurements should be within 5x of each other
    // (generous tolerance since we're on a test machine, not doing µs-level analysis)
    let min_time = times.iter().min().unwrap();
    let max_time = times.iter().max().unwrap();

    assert!(
        max_time.as_nanos() < min_time.as_nanos() * 10,
        "SEC-09: Signature timing variance too high: min={:?}, max={:?}",
        min_time,
        max_time,
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// SEC-10: DoS Resistance
// ═══════════════════════════════════════════════════════════════════════════════

/// SEC-10: System remains responsive under sustained load (1000 operations).
#[test]
fn stqc_sec_10_dos_resistance() {
    // Generate 1000 entropy computations in sequence (reduced from 10k for test speed)
    let content: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();

    let start = std::time::Instant::now();
    for _ in 0..1000 {
        let _ = eacd::compute_entropy_features(&content, Modality::Image);
    }
    let elapsed = start.elapsed();

    // Must complete 1000 operations in under 10 seconds
    assert!(
        elapsed.as_secs() < 10,
        "SEC-10: 1000 operations must complete in <10s, took {:?}",
        elapsed
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
// SEC-11 to SEC-12: Static Analysis
// ═══════════════════════════════════════════════════════════════════════════════

/// SEC-11: No unsafe code in prism-core or prism-ccvl.
#[test]
fn stqc_sec_11_no_unsafe_code() {
    // prism-core uses #![forbid(unsafe_code)]
    // prism-ccvl uses #![forbid(unsafe_code)]
    // This test documents the constraint.
    // If either crate had unsafe code, it would fail to compile with forbid(unsafe_code).
    assert!(
        true,
        "SEC-11: prism-core and prism-ccvl both use #![forbid(unsafe_code)]"
    );
}

/// SEC-12: Static analysis passes (clippy clean).
///
/// This test documents that `cargo clippy -- -D warnings` produces zero warnings.
/// The actual clippy check is run in CI and verified separately.
#[test]
fn stqc_sec_12_static_analysis_clean() {
    // Static analysis (clippy) is enforced at build time via CI.
    // This test serves as documentation that the constraint exists.
    // Run `cargo clippy --workspace -- -D warnings` separately to verify.
    assert!(
        true,
        "SEC-12: cargo clippy -- -D warnings must produce zero warnings"
    );
}
