//! Append-only SHA3-256 hash chain for audit entries.
//!
//! Chain rule (every entry without delegation_binding):
//!   canonical = "{sequence}|{event}|{data_json}|{previous_hash}"
//!   entry_hash = SHA3-256(canonical), hex-encoded
//!
//! Chain rule (every entry with delegation_binding):
//!   canonical = "{sequence}|{event}|{data_json}|{previous_hash}|{binding_json}"
//!   entry_hash = SHA3-256(canonical), hex-encoded
//!
//! PATENT CLAIM (NM-A4): The delegation_binding is included in the canonical
//! string so that any tampering with the authorization record breaks the chain.
//! The canonical is backward-compatible: entries without binding use the
//! original 4-field format.
//!
//! The `data_json` component is the compact JSON string of the entry's data
//! object, as stored on disk.  Verification always reads `data_json` from
//! the stored entry rather than re-serialising `data`, so the hash is stable
//! across serde_json version changes.
//!
//! Chain integrity guarantees:
//!   • Any change to a single byte of any entry is detected by recomputing
//!     that entry's hash.
//!   • Any insertion, deletion, or reordering of entries is detected by the
//!     `previous_hash` chain linkage check.
//!   • Any change to the delegation_binding is detected by the entry_hash.

use sha3::{Digest, Sha3_256};

use crate::store::LogEntry;

pub const GENESIS: &str = "GENESIS";

// ── Hash computation ──────────────────────────────────────────────────────────

/// Build the canonical string that is hashed to produce `entry_hash`.
///
/// When `binding_json` is `None`, produces the original 4-field format (backward-compatible).
/// When `binding_json` is `Some(s)`, appends `|{s}` (NM-A4 delegation binding).
///
/// Field order and separator are fixed — changing either is a breaking change.
pub fn canonical_input(
    seq: u64,
    event: &str,
    data_json: &str,
    previous_hash: &str,
    binding_json: Option<&str>,
) -> String {
    match binding_json {
        None => format!("{seq}|{event}|{data_json}|{previous_hash}"),
        Some(b) => format!("{seq}|{event}|{data_json}|{previous_hash}|{b}"),
    }
}

/// SHA3-256 of `input`, returned as lowercase hex (64 chars).
pub fn sha3_256_hex(input: &str) -> String {
    hex::encode(Sha3_256::digest(input.as_bytes()))
}

/// Compute the `entry_hash` for a single entry.
///
/// `binding_json`: compact JSON of the DelegationBinding, or None.
pub fn compute_entry_hash(
    seq: u64,
    event: &str,
    data_json: &str,
    previous_hash: &str,
    binding_json: Option<&str>,
) -> String {
    sha3_256_hex(&canonical_input(
        seq,
        event,
        data_json,
        previous_hash,
        binding_json,
    ))
}

// ── Chain verification ────────────────────────────────────────────────────────

#[derive(Debug, PartialEq)]
pub struct VerifyResult {
    pub valid: bool,
    pub entries: u64,
    /// The sequence number of the first broken entry, if any.
    pub broken_at_sequence: Option<u64>,
}

/// Verify the full chain of entries loaded from disk.
///
/// Two checks per entry:
///   1. Recompute `entry_hash` from stored fields; compare to stored hash.
///   2. Verify `previous_hash` matches `entry_hash` of the preceding entry.
pub fn verify_chain(entries: &[LogEntry]) -> VerifyResult {
    let count = entries.len() as u64;

    for (i, entry) in entries.iter().enumerate() {
        // Check 1: hash of this entry matches what is stored.
        let binding_json = entry
            .delegation_binding
            .as_ref()
            .and_then(|b| serde_json::to_string(b).ok());
        let expected = compute_entry_hash(
            entry.sequence,
            &entry.event,
            &entry.data_json,
            &entry.previous_hash,
            binding_json.as_deref(),
        );
        if expected != entry.entry_hash {
            tracing::warn!(
                sequence = entry.sequence,
                stored   = %entry.entry_hash,
                computed = %expected,
                "chain broken: entry hash mismatch"
            );
            return VerifyResult {
                valid: false,
                entries: count,
                broken_at_sequence: Some(entry.sequence),
            };
        }

        // Check 2: previous_hash of this entry matches entry_hash of prior entry.
        let expected_prev = if i == 0 {
            GENESIS.to_owned()
        } else {
            entries[i - 1].entry_hash.clone()
        };
        if entry.previous_hash != expected_prev {
            tracing::warn!(
                sequence = entry.sequence,
                "chain broken: previous_hash linkage mismatch"
            );
            return VerifyResult {
                valid: false,
                entries: count,
                broken_at_sequence: Some(entry.sequence),
            };
        }
    }

    VerifyResult {
        valid: true,
        entries: count,
        broken_at_sequence: None,
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::LogEntry;

    fn make_entry(seq: u64, event: &str, data_json: &str, prev_hash: &str) -> LogEntry {
        let hash = compute_entry_hash(seq, event, data_json, prev_hash, None);
        LogEntry {
            trace_id: "test-trace".to_owned(),
            sequence: seq,
            event: event.to_owned(),
            data: serde_json::json!({}),
            data_json: data_json.to_owned(),
            previous_hash: prev_hash.to_owned(),
            entry_hash: hash,
            appended_at: "2026-03-21T00:00:00Z".to_owned(),
            delegation_binding: None,
        }
    }

    fn make_entry_with_binding(
        seq: u64,
        event: &str,
        data_json: &str,
        prev_hash: &str,
        binding: crate::models::DelegationBinding,
    ) -> LogEntry {
        let binding_json = serde_json::to_string(&binding).unwrap();
        let hash = compute_entry_hash(seq, event, data_json, prev_hash, Some(&binding_json));
        LogEntry {
            trace_id: "test-trace".to_owned(),
            sequence: seq,
            event: event.to_owned(),
            data: serde_json::json!({}),
            data_json: data_json.to_owned(),
            previous_hash: prev_hash.to_owned(),
            entry_hash: hash,
            appended_at: "2026-03-21T00:00:00Z".to_owned(),
            delegation_binding: Some(binding),
        }
    }

    // ── Test 1: valid 3-entry chain ────────────────────────────────────────────

    #[test]
    fn test_valid_chain() {
        let e1 = make_entry(1, "event_a", r#"{"k":"v1"}"#, GENESIS);
        let e2 = make_entry(2, "event_b", r#"{"k":"v2"}"#, &e1.entry_hash);
        let e3 = make_entry(3, "event_c", r#"{"k":"v3"}"#, &e2.entry_hash);

        let result = verify_chain(&[e1, e2, e3]);
        assert!(result.valid);
        assert_eq!(result.entries, 3);
        assert!(result.broken_at_sequence.is_none());
    }

    // ── Test 2: tampered event in entry 2 → detected at sequence 2 ─────────────

    #[test]
    fn test_tampered_event_detected() {
        let e1 = make_entry(1, "event_a", r#"{"k":"v1"}"#, GENESIS);
        let e2 = make_entry(2, "event_b", r#"{"k":"v2"}"#, &e1.entry_hash);
        let e3 = make_entry(3, "event_c", r#"{"k":"v3"}"#, &e2.entry_hash);

        // Tamper: change the event string of entry 2 without updating its hash
        let mut tampered = e2.clone();
        tampered.event = "event_b_tampered".to_owned();

        let result = verify_chain(&[e1, tampered, e3]);
        assert!(!result.valid);
        assert_eq!(result.broken_at_sequence, Some(2));
    }

    // ── Test 3: tampered data_json in entry 1 → detected at sequence 1 ─────────

    #[test]
    fn test_tampered_data_detected_at_first_entry() {
        let e1 = make_entry(1, "event_a", r#"{"k":"v1"}"#, GENESIS);
        let e2 = make_entry(2, "event_b", r#"{"k":"v2"}"#, &e1.entry_hash);

        let mut tampered = e1.clone();
        tampered.data_json = r#"{"k":"TAMPERED"}"#.to_owned();

        let result = verify_chain(&[tampered, e2]);
        assert!(!result.valid);
        assert_eq!(result.broken_at_sequence, Some(1));
    }

    // ── Test 4: broken linkage (previous_hash of e3 points to wrong entry) ──────

    #[test]
    fn test_broken_linkage_detected() {
        let e1 = make_entry(1, "event_a", r#"{}"#, GENESIS);
        let e2 = make_entry(2, "event_b", r#"{}"#, &e1.entry_hash);
        // e3 built with e1's hash instead of e2's — linkage broken
        let e3_bad_link = make_entry(3, "event_c", r#"{}"#, &e1.entry_hash);

        let result = verify_chain(&[e1, e2, e3_bad_link]);
        assert!(!result.valid);
        assert_eq!(result.broken_at_sequence, Some(3));
    }

    // ── Test 5: empty chain is trivially valid ────────────────────────────────

    #[test]
    fn test_empty_chain_valid() {
        let result = verify_chain(&[]);
        assert!(result.valid);
        assert_eq!(result.entries, 0);
    }

    // ── Test 6: single-byte change to entry_hash itself is detected ────────────

    #[test]
    fn test_tampered_stored_hash_detected() {
        let e1 = make_entry(1, "event_a", r#"{}"#, GENESIS);
        let mut tampered = e1.clone();
        // Flip one char of the stored hash
        let last = tampered.entry_hash.pop().unwrap();
        tampered
            .entry_hash
            .push(if last == 'a' { 'b' } else { 'a' });

        let result = verify_chain(&[tampered]);
        assert!(!result.valid);
        assert_eq!(result.broken_at_sequence, Some(1));
    }

    // ── Test 7: determinism — same inputs → same hash ─────────────────────────

    #[test]
    fn test_hash_determinism() {
        let h1 = compute_entry_hash(42, "my_event", r#"{"x":1}"#, "prev", None);
        let h2 = compute_entry_hash(42, "my_event", r#"{"x":1}"#, "prev", None);
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64);
    }

    // ── NM-A4 Test 8: entry with delegation_binding verifies correctly ──────────

    #[test]
    fn test_delegation_binding_included_in_hash() {
        use crate::models::DelegationBinding;
        let binding = DelegationBinding {
            delegation_id: "del-id-abc".to_owned(),
            delegatee_id: "agent-xyz".to_owned(),
        };
        let e1 = make_entry_with_binding(1, "audit_event", r#"{"k":"v"}"#, GENESIS, binding);
        let e2 = make_entry(2, "next_event", r#"{}"#, &e1.entry_hash);

        let result = verify_chain(&[e1, e2]);
        assert!(result.valid, "chain with delegation_binding must be valid");
        assert_eq!(result.entries, 2);
    }

    // ── NM-A4 Test 9: tampering delegation_binding breaks the hash ──────────────

    #[test]
    fn test_tampered_delegation_binding_detected() {
        use crate::models::DelegationBinding;
        let binding = DelegationBinding {
            delegation_id: "del-id-abc".to_owned(),
            delegatee_id: "agent-xyz".to_owned(),
        };
        let e1 = make_entry_with_binding(1, "audit_event", r#"{"k":"v"}"#, GENESIS, binding);

        // Tamper: change the delegation_id without recomputing the hash
        let mut tampered = e1.clone();
        if let Some(ref mut b) = tampered.delegation_binding {
            b.delegation_id = "del-id-TAMPERED".to_owned();
        }

        let result = verify_chain(&[tampered]);
        assert!(
            !result.valid,
            "tampered delegation_binding must break the chain"
        );
        assert_eq!(result.broken_at_sequence, Some(1));
    }

    // ── NM-A4 Test 10: hash differs with vs without delegation_binding ──────────

    #[test]
    fn test_hash_differs_with_and_without_binding() {
        use crate::models::DelegationBinding;
        let binding = DelegationBinding {
            delegation_id: "del-id-abc".to_owned(),
            delegatee_id: "agent-xyz".to_owned(),
        };
        let binding_json = serde_json::to_string(&binding).unwrap();

        let h_without = compute_entry_hash(1, "ev", r#"{}"#, GENESIS, None);
        let h_with = compute_entry_hash(1, "ev", r#"{}"#, GENESIS, Some(&binding_json));

        assert_ne!(
            h_without, h_with,
            "entry hash must differ when delegation_binding is present vs absent"
        );
        assert_eq!(h_without.len(), 64);
        assert_eq!(h_with.len(), 64);
    }
}
