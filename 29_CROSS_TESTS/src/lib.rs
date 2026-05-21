//! Cross-system integration tests: AI-QBFT × PRISM.
//!
//! Proves the shared cryptographic and mathematical foundations:
//!
//! 1. **Dilithium-3 interoperability**: A keypair from AI-QBFT can produce signatures
//!    verified by PRISM (and vice versa), using the same `pqcrypto-dilithium 0.5` library.
//!
//! 2. **Shannon entropy consistency**: Both EBAI (AI-QBFT leader selection) and
//!    EACD (PRISM content detection) use Shannon entropy with identical semantics.
//!
//! 3. **BFT quorum properties**: Both AI-QBFT consensus and PRISM MPCV use
//!    2f+1 quorum thresholds satisfying the quorum intersection lemma.

#[cfg(test)]
mod dilithium_interop_tests {
    //! Proves that Dilithium-3 signatures produced by one subsystem
    //! are verifiable by the other, since both use `pqcrypto-dilithium 0.5`.

    use aiqbft_core::ports::CryptoPort;
    use aiqbft_crypto::RealCrypto;
    use prism_core::ports::{Signer, SignatureVerifier};
    use prism_crypto::PrismCrypto;

    #[test]
    fn test_aiqbft_sign_prism_verify() {
        // AI-QBFT produces a signature
        let qbft_crypto = RealCrypto::new();
        let message = b"cross-system provenance attestation";
        let qbft_sig = qbft_crypto.dilithium_sign(message);
        let qbft_pk = qbft_crypto.local_public_key();

        // Convert AI-QBFT types to PRISM types (same underlying Vec<u8>)
        let prism_pk = prism_types::crypto::DilithiumPublicKey(qbft_pk.0.clone());
        let prism_sig = prism_types::crypto::DilithiumSignature(qbft_sig.0.clone());

        // PRISM verifies the AI-QBFT signature
        let prism_crypto = PrismCrypto::new();
        let valid = <PrismCrypto as SignatureVerifier>::verify(
            &prism_crypto,
            &prism_pk,
            message,
            &prism_sig,
        )
        .unwrap();

        assert!(
            valid,
            "PRISM must verify signatures produced by AI-QBFT (same Dilithium-3 library)"
        );
    }

    #[test]
    fn test_prism_sign_aiqbft_verify() {
        // PRISM produces a signature
        let prism_crypto = PrismCrypto::new();
        let message = b"content provenance certificate payload";
        let prism_sig = prism_crypto.sign(message).unwrap();
        let prism_pk = prism_crypto.public_key();

        // Convert PRISM types to AI-QBFT types (same underlying Vec<u8>)
        let qbft_pk = aiqbft_types::crypto::DilithiumPublicKey(prism_pk.0.clone());
        let qbft_sig = aiqbft_types::crypto::DilithiumSignature(prism_sig.0.clone());

        // AI-QBFT verifies the PRISM signature
        let qbft_crypto = RealCrypto::new();
        let valid = qbft_crypto.dilithium_verify(&qbft_pk, message, &qbft_sig);

        assert!(
            valid,
            "AI-QBFT must verify signatures produced by PRISM (same Dilithium-3 library)"
        );
    }

    #[test]
    fn test_cross_system_wrong_key_fails() {
        // AI-QBFT signs
        let qbft_crypto = RealCrypto::new();
        let message = b"should fail with wrong key";
        let qbft_sig = qbft_crypto.dilithium_sign(message);

        // Use a DIFFERENT key from PRISM
        let prism_crypto = PrismCrypto::new();
        let wrong_pk = prism_crypto.public_key();
        let prism_sig = prism_types::crypto::DilithiumSignature(qbft_sig.0.clone());

        let valid = <PrismCrypto as SignatureVerifier>::verify(
            &prism_crypto,
            &wrong_pk,
            message,
            &prism_sig,
        )
        .unwrap();

        assert!(
            !valid,
            "Cross-system verification with wrong key must fail"
        );
    }

    #[test]
    fn test_dilithium3_key_sizes_match() {
        let qbft_crypto = RealCrypto::new();
        let prism_crypto = PrismCrypto::new();

        let qbft_pk = qbft_crypto.local_public_key();
        let prism_pk = prism_crypto.public_key();

        assert_eq!(
            qbft_pk.0.len(),
            prism_pk.0.len(),
            "Both subsystems must use Dilithium-3 with identical PK sizes"
        );
        assert_eq!(qbft_pk.0.len(), 1952, "Dilithium-3 PK = 1952 bytes");

        let qbft_sig = qbft_crypto.dilithium_sign(b"size check");
        let prism_sig = prism_crypto.sign(b"size check").unwrap();

        // Dilithium-3 signatures are variable length but typically ~3293 bytes
        assert!(
            qbft_sig.0.len() > 3000 && qbft_sig.0.len() < 3500,
            "AI-QBFT sig size {} outside expected range",
            qbft_sig.0.len()
        );
        assert!(
            prism_sig.0.len() > 3000 && prism_sig.0.len() < 3500,
            "PRISM sig size {} outside expected range",
            prism_sig.0.len()
        );
    }
}

#[cfg(test)]
mod shannon_entropy_tests {
    //! Proves that Shannon entropy computation is consistent across both subsystems.
    //! AI-QBFT uses it for EBAI (leader selection fairness bounds).
    //! PRISM uses it for EACD (content authenticity detection).

    use aiqbft_core::leader_selection::shannon_entropy as qbft_shannon;
    use prism_core::entropy_math::shannon_entropy as prism_shannon;

    #[test]
    fn test_shannon_entropy_identical_results() {
        // Both subsystems must compute identical Shannon entropy for the same distribution
        let uniform_4 = vec![0.25, 0.25, 0.25, 0.25]; // H = 2.0 bits
        let qbft_h = qbft_shannon(&uniform_4);
        let prism_h = prism_shannon(&uniform_4);

        assert!(
            (qbft_h - prism_h).abs() < 1e-12,
            "Shannon entropy must be identical: AI-QBFT={}, PRISM={}",
            qbft_h,
            prism_h
        );
        assert!(
            (qbft_h - 2.0).abs() < 1e-10,
            "Uniform(4) entropy should be 2.0 bits, got {}",
            qbft_h
        );
    }

    #[test]
    fn test_shannon_entropy_binary_distribution() {
        // Fair coin: H = 1.0 bit
        let binary = vec![0.5, 0.5];
        let qbft_h = qbft_shannon(&binary);
        let prism_h = prism_shannon(&binary);

        assert!(
            (qbft_h - prism_h).abs() < 1e-12,
            "Binary entropy mismatch: AI-QBFT={}, PRISM={}",
            qbft_h,
            prism_h
        );
        assert!(
            (qbft_h - 1.0).abs() < 1e-10,
            "Fair coin entropy should be 1.0 bit, got {}",
            qbft_h
        );
    }

    #[test]
    fn test_shannon_entropy_skewed_distribution() {
        // Skewed: H < log2(n) for non-uniform
        let skewed = vec![0.9, 0.05, 0.05];
        let qbft_h = qbft_shannon(&skewed);
        let prism_h = prism_shannon(&skewed);

        assert!(
            (qbft_h - prism_h).abs() < 1e-12,
            "Skewed entropy mismatch: AI-QBFT={}, PRISM={}",
            qbft_h,
            prism_h
        );

        // Both should agree this is low entropy (< 1 bit for a 3-symbol dist)
        assert!(qbft_h < 1.0, "Skewed(0.9,0.05,0.05) should have H < 1.0");
        assert!(qbft_h > 0.0, "Non-degenerate distribution has H > 0");
    }

    #[test]
    fn test_shannon_entropy_degenerate() {
        // Deterministic: H = 0
        let deterministic = vec![1.0];
        let qbft_h = qbft_shannon(&deterministic);
        let prism_h = prism_shannon(&deterministic);

        assert!(
            (qbft_h - prism_h).abs() < 1e-12,
            "Degenerate entropy mismatch"
        );
        assert!(
            qbft_h.abs() < 1e-12,
            "Deterministic distribution should have H = 0"
        );
    }
}

#[cfg(test)]
mod bft_quorum_tests {
    //! Proves that both AI-QBFT consensus and PRISM MPCV satisfy the
    //! BFT quorum intersection lemma: any two quorums overlap in > f members.

    use aiqbft_core::quorum::{max_byzantine_for_n, quorum_for_n, verify_quorum_intersection};

    #[test]
    fn test_quorum_intersection_holds_for_both_systems() {
        // For standard BFT configurations (n = 3f+1), verify both systems'
        // quorum thresholds guarantee the intersection property.
        for n in [4, 7, 10, 13, 31, 100] {
            let f = max_byzantine_for_n(n);
            let qbft_quorum = quorum_for_n(n);
            let prism_quorum = prism_core::quorum::quorum_threshold(n, f);

            // Both must be 2f+1 for n = 3f+1
            assert_eq!(
                qbft_quorum, prism_quorum,
                "Quorum mismatch for n={}: AI-QBFT={}, PRISM={}",
                n, qbft_quorum, prism_quorum
            );

            // Verify AI-QBFT's intersection property holds
            assert!(
                verify_quorum_intersection(n, f),
                "Quorum intersection failed for n={}, f={}",
                n,
                f
            );

            // Verify overlap > f: two quorums of size q from n members
            // overlap in at least 2q - n = 2(2f+1) - (3f+1) = f+1 > f
            let overlap = 2 * qbft_quorum - n;
            assert!(
                overlap > f,
                "Overlap {} must exceed f={} for n={}",
                overlap,
                f,
                n
            );
        }
    }

    #[test]
    fn test_max_byzantine_consistent() {
        for n in [4, 7, 10, 13, 31, 100] {
            let qbft_f = max_byzantine_for_n(n);
            let prism_f = prism_core::quorum::max_byzantine(n);

            assert_eq!(
                qbft_f, prism_f,
                "max_byzantine mismatch for n={}: AI-QBFT={}, PRISM={}",
                n, qbft_f, prism_f
            );

            // Standard BFT: f = (n-1)/3
            assert_eq!(qbft_f, (n - 1) / 3);
        }
    }

    #[test]
    fn test_dual_system_safety_guarantee() {
        // The critical safety property: if AI-QBFT consensus reaches quorum AND
        // PRISM MPCV reaches quorum with the same validator set, then the combined
        // system has at most f Byzantine nodes, and each quorum has >f honest members.
        //
        // This means: a content attestation approved by MPCV quorum AND a block
        // committed by AI-QBFT quorum cannot BOTH be invalid — at least f+1
        // validators are in the intersection and at most f are Byzantine.

        let n = 31; // 31 validators
        let f = max_byzantine_for_n(n); // f = 10
        let quorum = quorum_for_n(n); // q = 21

        // Minimum honest in any quorum = quorum - f
        let min_honest = quorum - f;
        assert!(
            min_honest > f,
            "Honest majority in quorum required: {} honest vs {} max Byzantine",
            min_honest,
            f
        );

        // Two quorums overlap in at least 2q - n = 2*21 - 31 = 11 > f=10
        let overlap = 2 * quorum - n;
        assert!(
            overlap > f,
            "Quorum overlap {} must exceed Byzantine bound f={}",
            overlap,
            f
        );

        // At least one honest node in the overlap guarantees cross-system consistency
        let min_honest_overlap = overlap - f;
        assert!(
            min_honest_overlap >= 1,
            "At least 1 honest node must be in the quorum overlap"
        );
    }
}

#[cfg(test)]
mod hash_diversity_tests {
    //! Verifies that the two subsystems use DIFFERENT hash functions
    //! (SHA-256 vs SHA3-256) for cryptographic diversity.
    //! This is intentional — if one hash function is broken,
    //! the other subsystem remains secure.

    use aiqbft_core::ports::CryptoPort;
    use aiqbft_crypto::RealCrypto;
    use prism_core::ports::Hasher;
    use prism_crypto::PrismCrypto;

    #[test]
    fn test_hash_functions_are_different() {
        let data = b"test data for hash comparison";

        // AI-QBFT uses SHA-256
        let qbft_crypto = RealCrypto::new();
        let qbft_hash = qbft_crypto.sha256(data);

        // PRISM uses SHA3-256
        let prism_crypto = PrismCrypto::new();
        let prism_hash = <PrismCrypto as Hasher>::hash(&prism_crypto, data);

        // Both are 32 bytes
        assert_eq!(qbft_hash.len(), 32);
        assert_eq!(prism_hash.len(), 32);

        // But DIFFERENT outputs (SHA-256 vs SHA3-256 are distinct algorithms)
        assert_ne!(
            qbft_hash, prism_hash,
            "SHA-256 and SHA3-256 must produce different hashes for the same input. \
             This cryptographic diversity protects the system if one algorithm is compromised."
        );
    }

    #[test]
    fn test_both_hashes_are_deterministic() {
        let data = b"determinism check";

        let qbft = RealCrypto::new();
        let prism = PrismCrypto::new();

        let q1 = qbft.sha256(data);
        let q2 = qbft.sha256(data);
        assert_eq!(q1, q2, "AI-QBFT SHA-256 must be deterministic");

        let p1 = <PrismCrypto as Hasher>::hash(&prism, data);
        let p2 = <PrismCrypto as Hasher>::hash(&prism, data);
        assert_eq!(p1, p2, "PRISM SHA3-256 must be deterministic");
    }
}
