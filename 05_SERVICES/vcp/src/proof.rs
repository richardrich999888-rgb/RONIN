//! VCP proof generation and verification.
//!
//! Two distinct hash types are produced per evaluation:
//!
//! 1. `content_classification_hash` — deterministic fingerprint of the
//!    AI inference result.  Contains ONLY content-derived fields:
//!      content_hash, prism_score, ccvl_score, model_version
//!    Canonical format (field order is fixed — never reorder):
//!      "content_hash={}&prism_score={:.6}&ccvl_score={:.6}&model_version={}"
//!    Property: same content evaluated by the same model always produces
//!    the same hash, regardless of when or by whom it was evaluated.
//!    This is the PATENT CLAIM — tamper-evidence for AI inference results.
//!
//! 2. `transaction_proof_hash` — per-evaluation anchor in the Chrono audit chain.
//!    Built over the content_classification_hash + temporal identifiers:
//!      "content_classification_hash={}&timestamp={}&request_id={}"
//!    Expected to differ per evaluation even for identical content.
//!    This is the ledger anchor — it binds a specific evaluation instance
//!    to the Chrono append-only log.
//!
//! The `{:.6}` format specifier guarantees exactly 6 decimal places regardless
//! of the actual score value, making the encoding unambiguous across languages.

use sha3::{Digest, Sha3_256};

// ── Public API ────────────────────────────────────────────────────────────────

/// SHA3-256 of `input`, returned as lowercase hex (64 characters).
pub fn sha3_256_hex(input: &str) -> String {
    let hash = Sha3_256::digest(input.as_bytes());
    hex::encode(hash)
}

/// Verify: recompute SHA3-256 of `canonical` and compare to `hash`.
/// Works for both content_classification and transaction hashes —
/// both are SHA3-256 of their respective canonical strings.
pub fn verify(hash: &str, canonical: &str) -> bool {
    sha3_256_hex(canonical) == hash
}

// ── Content-classification hash ───────────────────────────────────────────────

// PATENT NOTE: This hash is the cryptographic proof that a specific
// AI inference (identified by content_hash + model_version) produced
// a specific result (prism_score + ccvl_score). It contains no
// timestamp or session data, so the same content evaluated by the
// same model always produces the same hash. This is the tamper-
// evidence claim in the VCP patent (NM-4 through NM-6).

/// Build the content-classification canonical string.
///
/// Contains ONLY fields that are fully determined by the content bytes and the
/// deployed model version.  Deliberately excludes:
///   - `request_id`     — UUID assigned per HTTP request (non-deterministic)
///   - `aip_token_jti`  — per-token claim (non-deterministic)
///   - `timestamp`      — wall-clock time (non-deterministic)
///
/// Field order is fixed — never reorder (breaking API change).
/// Score precision is exactly 6 decimal places — prevents floating-point
/// representation attacks.
pub fn content_classification_canonical(
    content_hash: &str,
    prism_score: f64,
    ccvl_score: f64,
    model_version: &str,
) -> String {
    format!(
        "content_hash={}&prism_score={:.6}&ccvl_score={:.6}&model_version={}",
        content_hash, prism_score, ccvl_score, model_version
    )
}

/// SHA3-256 of the content-classification canonical string, as lowercase hex.
///
/// See `content_classification_canonical` for semantics and invariants.
pub fn content_classification_hash(
    content_hash: &str,
    prism_score: f64,
    ccvl_score: f64,
    model_version: &str,
) -> String {
    sha3_256_hex(&content_classification_canonical(
        content_hash,
        prism_score,
        ccvl_score,
        model_version,
    ))
}

// ── Transaction proof hash ────────────────────────────────────────────────────

/// Build the transaction canonical string.
///
/// The transaction hash anchors a specific evaluation instance to the Chrono
/// audit log.  It is built over the `content_classification_hash` (which
/// commits to the full inference fingerprint) plus per-evaluation identifiers.
///
/// Field order is fixed — never reorder (breaking API change).
pub fn transaction_canonical(
    content_classification_hash: &str,
    timestamp: &str,
    request_id: &str,
) -> String {
    format!(
        "content_classification_hash={}&timestamp={}&request_id={}",
        content_classification_hash, timestamp, request_id
    )
}

/// SHA3-256 of the transaction canonical string, as lowercase hex.
///
/// See `transaction_canonical` for semantics and invariants.
pub fn compute_transaction_proof_hash(
    content_classification_hash: &str,
    timestamp: &str,
    request_id: &str,
) -> String {
    sha3_256_hex(&transaction_canonical(
        content_classification_hash,
        timestamp,
        request_id,
    ))
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    const CONTENT_HASH: &str = "a3f1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1";
    const MODEL_VERSION: &str = "prism-v0.2.0";
    const PRISM_SCORE: f64 = 0.315269;
    const CCVL_SCORE: f64 = 0.750000;

    // ── Test 1: content_classification_hash roundtrip via verify ─────────────

    #[test]
    fn test_generate_verify_roundtrip() {
        let canon =
            content_classification_canonical(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let hash = sha3_256_hex(&canon);

        assert_eq!(hash.len(), 64, "SHA3-256 hex must be 64 characters");
        assert!(
            hash.chars().all(|c| c.is_ascii_hexdigit()),
            "hash must be lowercase hex"
        );
        assert!(verify(&hash, &canon), "roundtrip verify must succeed");
    }

    // ── Test 2: tampered canonical → verify fails ─────────────────────────────

    #[test]
    fn test_tampered_canonical_input_rejected() {
        let canon =
            content_classification_canonical(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let hash = sha3_256_hex(&canon);

        let tampered = canon.replacen('a', "b", 1);
        assert_ne!(tampered, canon, "test setup: tampered must differ");
        assert!(
            !verify(&hash, &tampered),
            "tampered canonical must not verify"
        );
    }

    // ── Test 3: determinism — same inputs always produce same hash ─────────────

    #[test]
    fn test_determinism() {
        let h1 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let h2 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        assert_eq!(
            h1, h2,
            "same inputs must produce same content_classification_hash"
        );
    }

    // ── Test 4: ccvl_score formatted to exactly 6 decimal places ─────────────

    #[test]
    fn test_score_formatted_to_6dp() {
        let canon = content_classification_canonical(CONTENT_HASH, 0.5, 0.7, MODEL_VERSION);
        assert!(
            canon.contains("ccvl_score=0.700000"),
            "ccvl_score must be formatted to 6 dp; got: {canon}"
        );
        assert!(
            canon.contains("prism_score=0.500000"),
            "prism_score must be formatted to 6 dp; got: {canon}"
        );
        let canon2 =
            content_classification_canonical(CONTENT_HASH, 1.0 / 3.0, 1.0 / 3.0, MODEL_VERSION);
        assert!(
            canon2.contains("prism_score=0.333333"),
            "1/3 must be truncated to 6 dp; got: {canon2}"
        );
        assert!(
            canon2.contains("ccvl_score=0.333333"),
            "1/3 ccvl must be truncated to 6 dp; got: {canon2}"
        );
    }

    // ── Test 5: different ccvl_score → different content_classification_hash ──

    #[test]
    fn test_different_scores_different_hashes() {
        let h1 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, 0.500000, MODEL_VERSION);
        let h2 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, 0.500001, MODEL_VERSION);
        assert_ne!(h1, h2, "different ccvl_score must produce different hash");
    }

    // ── Test 6: wrong hash against correct canonical → verify fails ───────────

    #[test]
    fn test_wrong_hash_rejected() {
        let canon =
            content_classification_canonical(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let wrong_hash = "0".repeat(64);
        assert!(!verify(&wrong_hash, &canon), "wrong hash must not verify");
    }

    // ── Test 7: content_classification canonical field order ──────────────────

    #[test]
    fn test_canonical_field_order() {
        let canon = content_classification_canonical("hash-X", 0.123456, 0.654321, "model-Y");
        assert_eq!(
            canon,
            "content_hash=hash-X&prism_score=0.123456&ccvl_score=0.654321&model_version=model-Y"
        );
    }

    // ── Test 8: transaction canonical field order ─────────────────────────────

    #[test]
    fn test_transaction_canonical_field_order() {
        let tx_canon = transaction_canonical("cch-ABC", "2026-01-01T00:00:00Z", "req-123");
        assert_eq!(
            tx_canon,
            "content_classification_hash=cch-ABC&timestamp=2026-01-01T00:00:00Z&request_id=req-123"
        );
    }

    // ── Test 9: content_classification_hash excludes per-request fields ────────

    #[test]
    fn test_classification_hash_excludes_per_request_fields() {
        // Two different evaluations of the same content
        let h1 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let h2 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        assert_eq!(h1, h2, "classification hash must be request-independent");

        // transaction_proof_hash MUST differ (uses request_id and timestamp)
        let t1 = compute_transaction_proof_hash(&h1, "2026-01-01T00:00:00Z", "req-001");
        let t2 = compute_transaction_proof_hash(&h2, "2026-06-15T12:00:00Z", "req-002");
        assert_ne!(t1, t2, "transaction_proof_hash must differ across requests");

        // The canonical must not contain per-request fields
        let canon =
            content_classification_canonical(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        assert!(
            !canon.contains("request_id"),
            "canonical must not contain request_id"
        );
        assert!(!canon.contains("jti"), "canonical must not contain jti");
        assert!(!canon.contains("ts="), "canonical must not contain ts=");
    }

    // ── Test 10: prism_score changes content_classification_hash ─────────────

    #[test]
    fn test_classification_hash_content_sensitive() {
        let other_hash = "b4f2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2";
        let h1 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let h2 = content_classification_hash(other_hash, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        assert_ne!(
            h1, h2,
            "different content_hash must produce different classification hash"
        );
    }

    // ── Test 11: different ccvl_score → different classification hash ──────────

    #[test]
    fn test_classification_hash_score_sensitive() {
        let h1 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, 0.750000, MODEL_VERSION);
        let h2 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, 0.750001, MODEL_VERSION);
        assert_ne!(
            h1, h2,
            "different ccvl_score must produce different classification hash"
        );
    }

    // ── Test 12: different model_version → different classification hash ───────

    #[test]
    fn test_classification_hash_model_sensitive() {
        let h1 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, "prism-v0.2.0");
        let h2 = content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, "prism-v0.3.0");
        assert_ne!(
            h1, h2,
            "different model_version must produce different classification hash"
        );
    }

    // ── Test 13: canonical field order check ──────────────────────────────────

    #[test]
    fn test_classification_canonical_field_order() {
        let canon =
            content_classification_canonical(CONTENT_HASH, 0.315269, 0.654321, MODEL_VERSION);
        assert_eq!(
            canon,
            format!(
                "content_hash={}&prism_score=0.315269&ccvl_score=0.654321&model_version={}",
                CONTENT_HASH, MODEL_VERSION
            )
        );
        assert!(!canon.contains("request_id"), "must not contain request_id");
        assert!(!canon.contains("jti"), "must not contain jti");
        assert!(!canon.contains("ts="), "must not contain ts=");
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Tests 14-17: spec-required new tests
    // ─────────────────────────────────────────────────────────────────────────

    // TEST 14: content_classification_hash_is_deterministic
    // Call proof generation twice with identical inputs
    // (different timestamps, different request UUIDs).
    // Assert: content_classification_hash is identical
    // Assert: transaction_proof_hash is different
    #[test]
    fn test_content_classification_hash_is_deterministic() {
        let cch1 =
            content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let cch2 =
            content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        assert_eq!(
            cch1, cch2,
            "content_classification_hash must be identical for identical inputs"
        );

        // Different timestamps and request UUIDs
        let tx1 = compute_transaction_proof_hash(&cch1, "2026-03-21T10:00:00Z", "req-aaa-111");
        let tx2 = compute_transaction_proof_hash(&cch2, "2026-03-21T10:00:01Z", "req-bbb-222");
        assert_ne!(
            tx1, tx2,
            "transaction_proof_hash must differ for different timestamps/request_ids"
        );
    }

    // TEST 15: content_classification_hash_changes_with_score
    // Call with prism_score=0.3 then prism_score=0.4 (same content_hash).
    // Assert: content_classification_hash is different.
    // This proves score tampering is detectable.
    #[test]
    fn test_content_classification_hash_changes_with_score() {
        let cch_03 = content_classification_hash(CONTENT_HASH, 0.3, CCVL_SCORE, MODEL_VERSION);
        let cch_04 = content_classification_hash(CONTENT_HASH, 0.4, CCVL_SCORE, MODEL_VERSION);
        assert_ne!(
            cch_03, cch_04,
            "different prism_score must produce different content_classification_hash — score tampering is detectable"
        );
    }

    // TEST 16: verify_content_classification_hash
    // Generate proof → extract content_classification_hash + canonical_input
    // Call verify with that hash and canonical_input → assert valid=true
    // Tamper canonical_input by one character → assert valid=false
    #[test]
    fn test_verify_content_classification_hash() {
        let canon =
            content_classification_canonical(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);
        let hash =
            content_classification_hash(CONTENT_HASH, PRISM_SCORE, CCVL_SCORE, MODEL_VERSION);

        // Valid: hash matches canonical
        assert!(
            verify(&hash, &canon),
            "valid: verify must return true for correct pair"
        );

        // Tamper: change one character in canonical_input
        let tampered = canon.replacen('c', "d", 1);
        assert_ne!(tampered, canon, "test setup: tampered string must differ");
        assert!(
            !verify(&hash, &tampered),
            "tampered: verify must return false after tampering canonical_input"
        );
    }

    // TEST 17: six_decimal_precision_enforced
    // Generate proof with prism_score=0.315269123456
    // Assert: canonical_input contains "0.315269" not "0.315269123456"
    // This prevents floating-point representation attacks.
    #[test]
    fn test_six_decimal_precision_enforced() {
        let long_score = 0.315269123456_f64;
        let canon =
            content_classification_canonical(CONTENT_HASH, long_score, CCVL_SCORE, MODEL_VERSION);

        assert!(
            canon.contains("prism_score=0.315269"),
            "prism_score must be truncated to 6 dp; got: {canon}"
        );
        assert!(
            !canon.contains("0.315269123456"),
            "full precision must not appear in canonical; got: {canon}"
        );
    }
}
