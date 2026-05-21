//! Canonical payload construction tests — 6 tests

use kairon_contracts::build_canonical_signing_payload;

#[test]
fn test_canonical_payload_construction() {
    let p = build_canonical_signing_payload(
        "1.0",
        "content_hash_abc",
        "decision_hash_def",
        "proof_hash_ghi",
        "trace-999",
        42,
    );
    assert_eq!(
        p,
        "KTSv1|1.0|content_hash_abc|decision_hash_def|proof_hash_ghi|trace-999|42"
    );
}

#[test]
fn test_canonical_payload_deterministic() {
    let a = build_canonical_signing_payload("1.0", "H1", "H2", "H3", "T1", 0);
    let b = build_canonical_signing_payload("1.0", "H1", "H2", "H3", "T1", 0);
    assert_eq!(a, b);
}

#[test]
fn test_canonical_payload_field_order_matters() {
    let ab = build_canonical_signing_payload("1.0", "A", "B", "C", "T", 1);
    let ba = build_canonical_signing_payload("1.0", "B", "A", "C", "T", 1);
    assert_ne!(ab, ba);
}

#[test]
fn test_canonical_payload_chain_position_matters() {
    let p0 = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 0);
    let p1 = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 1);
    assert_ne!(p0, p1);
}

#[test]
fn test_canonical_payload_starts_with_domain_separator() {
    let p = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 0);
    assert!(p.starts_with("KTSv1|"));
}

#[test]
fn test_canonical_payload_seven_pipe_delimited_parts() {
    let p = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 99);
    let parts: Vec<&str> = p.split('|').collect();
    assert_eq!(parts.len(), 7);
    assert_eq!(parts[0], "KTSv1");
    assert_eq!(parts[1], "1.0");
    assert_eq!(parts[6], "99");
}
