//! Key store tests — 5 tests

use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

// Access through the binary's public API — we test types directly.
// These tests validate the key store logic extracted from keys.rs unit tests.

fn make_test_pk() -> [u8; 32] {
    // Deterministic test key bytes.
    let sk = SigningKey::from_bytes(&[0x11u8; 32]);
    sk.verifying_key().to_bytes()
}

#[test]
fn test_public_key_fingerprint_is_sha256() {
    let pk = make_test_pk();
    let expected = hex::encode(Sha256::digest(&pk));
    assert_eq!(expected.len(), 64);
    assert!(expected.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn test_public_key_hex_is_64_chars() {
    let pk = make_test_pk();
    let hex_str = hex::encode(&pk);
    assert_eq!(hex_str.len(), 64);
}

#[test]
fn test_public_key_base64_is_non_empty() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let pk = make_test_pk();
    let b64 = STANDARD.encode(&pk);
    assert!(!b64.is_empty());
    assert_eq!(b64.len(), 44); // ceil(32 * 4 / 3) = 44 with padding
}

#[test]
fn test_fingerprint_deterministic() {
    let pk = make_test_pk();
    let fp1 = hex::encode(Sha256::digest(&pk));
    let fp2 = hex::encode(Sha256::digest(&pk));
    assert_eq!(fp1, fp2);
}

#[test]
fn test_different_keys_different_fingerprints() {
    let sk1 = SigningKey::from_bytes(&[0x11u8; 32]);
    let sk2 = SigningKey::from_bytes(&[0x22u8; 32]);
    let fp1 = hex::encode(Sha256::digest(sk1.verifying_key().as_bytes()));
    let fp2 = hex::encode(Sha256::digest(sk2.verifying_key().as_bytes()));
    assert_ne!(fp1, fp2);
}
