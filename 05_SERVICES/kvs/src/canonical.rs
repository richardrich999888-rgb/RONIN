//! Canonical payload construction for KTS v1 artifact verification.
//!
//! Re-exports `build_canonical_signing_payload` from the shared contracts crate
//! so KVS and Gateway import from the same source.  Any drift between the two
//! would cause signature verification to fail.

pub use kairon_contracts::build_canonical_signing_payload;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_payload_construction() {
        let payload = build_canonical_signing_payload(
            "1.0",
            "abc123",
            "def456",
            "ghi789",
            "trace-001",
            0,
        );
        assert_eq!(payload, "KTSv1|1.0|abc123|def456|ghi789|trace-001|0");
    }

    #[test]
    fn test_canonical_payload_deterministic() {
        let a = build_canonical_signing_payload("1.0", "hash1", "hash2", "hash3", "tid", 5);
        let b = build_canonical_signing_payload("1.0", "hash1", "hash2", "hash3", "tid", 5);
        assert_eq!(a, b, "canonical payload must be deterministic");
    }

    #[test]
    fn test_canonical_payload_field_order_matters() {
        let ab = build_canonical_signing_payload("1.0", "A", "B", "C", "T", 1);
        let ba = build_canonical_signing_payload("1.0", "B", "A", "C", "T", 1);
        assert_ne!(ab, ba, "swapping content_hash and decision_hash must change payload");
    }

    #[test]
    fn test_canonical_payload_includes_version() {
        let p = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 0);
        assert!(p.starts_with("KTSv1|1.0|"));
    }

    #[test]
    fn test_canonical_payload_chain_position_matters() {
        let p0 = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 0);
        let p1 = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 1);
        assert_ne!(p0, p1, "chain_position must be part of payload");
    }

    #[test]
    fn test_canonical_payload_pipe_separator() {
        let p = build_canonical_signing_payload("1.0", "c", "d", "p", "t", 42);
        let parts: Vec<&str> = p.split('|').collect();
        assert_eq!(parts.len(), 7);
        assert_eq!(parts[0], "KTSv1");
        assert_eq!(parts[1], "1.0");
        assert_eq!(parts[6], "42");
    }
}
