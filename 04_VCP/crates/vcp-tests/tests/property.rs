//! Property-based tests for VCP v0.2.0.
//!
//! Uses `proptest` to verify invariants hold across random inputs.
//! These tests complement unit/integration tests by exploring the input
//! space more broadly.

use proptest::prelude::*;
use vcp_types::verification_level::VerificationLevel;

// =====================================================================
// Strategy helpers
// =====================================================================

fn arb_level() -> impl Strategy<Value = VerificationLevel> {
    (0u8..=5).prop_map(|code| VerificationLevel::from_u8(code).unwrap())
}

fn arb_probability() -> impl Strategy<Value = f64> {
    prop::num::f64::POSITIVE.prop_filter("in (0,1)", |v| *v > 0.0 && *v < 1.0)
}

// =====================================================================
// 1. Verification level properties
// =====================================================================

proptest! {
    #[test]
    fn level_total_order(a in arb_level(), b in arb_level()) {
        let lt = a < b;
        let eq = a == b;
        let gt = a > b;
        prop_assert!(
            (lt as u8 + eq as u8 + gt as u8) == 1,
            "Total order violated for {:?} vs {:?}", a, b
        );
    }

    #[test]
    fn level_trust_monotonic(a in arb_level(), b in arb_level()) {
        if a <= b {
            prop_assert!(a.base_trust() <= b.base_trust());
        }
    }

    #[test]
    fn level_u8_roundtrip(code in 0u8..=5) {
        let level = VerificationLevel::from_u8(code).unwrap();
        prop_assert_eq!(level.as_u8(), code);
    }

    #[test]
    fn level_invalid_u8_rejected(code in 6u8..=255) {
        prop_assert!(VerificationLevel::from_u8(code).is_err());
    }
}

// =====================================================================
// 2. Cascade algebra properties
// =====================================================================

proptest! {
    #[test]
    fn cascade_compose_commutative(a in arb_level(), b in arb_level()) {
        prop_assert_eq!(std::cmp::min(a, b), std::cmp::min(b, a));
    }

    #[test]
    fn cascade_compose_associative(a in arb_level(), b in arb_level(), c in arb_level()) {
        let left = std::cmp::min(std::cmp::min(a, b), c);
        let right = std::cmp::min(a, std::cmp::min(b, c));
        prop_assert_eq!(left, right);
    }

    #[test]
    fn cascade_conjoin_commutative(a in arb_level(), b in arb_level()) {
        prop_assert_eq!(std::cmp::max(a, b), std::cmp::max(b, a));
    }

    #[test]
    fn cascade_conjoin_associative(a in arb_level(), b in arb_level(), c in arb_level()) {
        let left = std::cmp::max(std::cmp::max(a, b), c);
        let right = std::cmp::max(a, std::cmp::max(b, c));
        prop_assert_eq!(left, right);
    }

    #[test]
    fn cascade_compose_idempotent(a in arb_level()) {
        prop_assert_eq!(std::cmp::min(a, a), a);
    }

    #[test]
    fn cascade_conjoin_idempotent(a in arb_level()) {
        prop_assert_eq!(std::cmp::max(a, a), a);
    }

    #[test]
    fn cascade_no_amplification(a in arb_level(), b in arb_level()) {
        prop_assert!(std::cmp::min(a, b) <= std::cmp::max(a, b));
    }
}

// =====================================================================
// 3. Negotiation properties
// =====================================================================

proptest! {
    #[test]
    fn negotiation_within_provider_max(req_min in arb_level(), prov_max in arb_level()) {
        let result = vcp_verifier::negotiate_level(req_min, prov_max, None);
        match result {
            Ok(level) => prop_assert!(level <= prov_max),
            Err(_) => prop_assert!(req_min > prov_max),
        }
    }

    #[test]
    fn negotiation_respects_requester_min(req_min in arb_level(), prov_max in arb_level()) {
        let result = vcp_verifier::negotiate_level(req_min, prov_max, None);
        match result {
            Ok(level) => prop_assert!(level >= req_min),
            Err(_) => prop_assert!(req_min > prov_max),
        }
    }

    #[test]
    fn negotiation_governance_raises_floor(
        req_min in arb_level(),
        prov_max in arb_level(),
        mandate in arb_level(),
    ) {
        let result = vcp_verifier::negotiate_level(req_min, prov_max, Some(mandate));
        match result {
            Ok(level) => {
                prop_assert!(level >= req_min);
                prop_assert!(level >= mandate);
                prop_assert!(level <= prov_max);
            }
            Err(_) => {
                let effective = std::cmp::max(req_min, mandate);
                prop_assert!(effective > prov_max);
            }
        }
    }

    #[test]
    fn negotiation_no_mandate_success_iff(req_min in arb_level(), prov_max in arb_level()) {
        let result = vcp_verifier::negotiate_level(req_min, prov_max, None);
        if req_min <= prov_max {
            prop_assert!(result.is_ok());
        } else {
            prop_assert!(result.is_err());
        }
    }
}

// =====================================================================
// 4. Physics invariant properties
// =====================================================================

proptest! {
    #[test]
    fn landauer_floor_non_negative(ops in 1u128..10_000_000_000u128, temp in 1.0f64..1000.0) {
        let floor = vcp_physics::landauer::compute_landauer_floor(ops, temp).unwrap();
        prop_assert!(floor >= 0.0);
    }

    #[test]
    fn landauer_floor_increases_with_temp(
        ops in 1u128..10_000_000u128,
        t1 in 1.0f64..500.0,
        delta in 1.0f64..500.0,
    ) {
        let t2 = t1 + delta;
        let floor1 = vcp_physics::landauer::compute_landauer_floor(ops, t1).unwrap();
        let floor2 = vcp_physics::landauer::compute_landauer_floor(ops, t2).unwrap();
        prop_assert!(floor2 > floor1);
    }

    #[test]
    fn landauer_floor_increases_with_ops(
        ops1 in 1u128..10_000_000u128,
        delta in 1u128..10_000_000u128,
        temp in 100.0f64..400.0,
    ) {
        let ops2 = ops1 + delta;
        let floor1 = vcp_physics::landauer::compute_landauer_floor(ops1, temp).unwrap();
        let floor2 = vcp_physics::landauer::compute_landauer_floor(ops2, temp).unwrap();
        prop_assert!(floor2 > floor1);
    }

    #[test]
    fn ml_ceiling_proportional_to_energy(energy in 0.001f64..1e6, factor in 1.001f64..100.0) {
        let ceil1 = vcp_physics::margolus_levitin::compute_ml_ceiling(energy).unwrap();
        let ceil2 = vcp_physics::margolus_levitin::compute_ml_ceiling(energy * factor).unwrap();
        let ratio = ceil2 / ceil1;
        prop_assert!((ratio - factor).abs() / factor < 1e-6);
    }

    #[test]
    fn shannon_min_proof_non_negative(p_fa in arb_probability(), p_fr in arb_probability()) {
        if let Ok(size) = vcp_physics::shannon::compute_min_proof_size(p_fa, p_fr) {
            prop_assert!(size > 0);
        }
    }

    #[test]
    fn entropy_monotonicity_detects_decrease(high in 5.0f64..100.0, low_delta in 0.1f64..4.9) {
        let low = high - low_delta;
        let values = vec![low, high, low]; // Violation at index 2
        let result = vcp_physics::entropy_arrow::verify_entropy_monotonicity(&values).unwrap();
        prop_assert!(!result.is_monotonic);
        prop_assert!(!result.violations.is_empty());
    }

    #[test]
    fn entropy_monotonic_always_passes(
        base in 1.0f64..50.0,
        d1 in 0.0f64..10.0,
        d2 in 0.0f64..10.0,
        d3 in 0.0f64..10.0,
    ) {
        let values = vec![base, base + d1, base + d1 + d2, base + d1 + d2 + d3];
        let result = vcp_physics::entropy_arrow::verify_entropy_monotonicity(&values).unwrap();
        prop_assert!(result.is_monotonic);
    }
}

// =====================================================================
// 5. Wire protocol properties
// =====================================================================

proptest! {
    #[test]
    fn frame_roundtrip(
        payload in proptest::collection::vec(any::<u8>(), 0..1000),
        msg_type in proptest::sample::select(vcp_wire::messages::ALL_MESSAGE_TYPES.to_vec()),
    ) {
        let frame = vcp_wire::frame::VCPFrame::new(msg_type, [0xAB; 16], payload.clone()).unwrap();
        let decoded = vcp_wire::frame::VCPFrame::decode(&frame.encode()).unwrap();
        prop_assert_eq!(decoded.payload, payload);
        prop_assert_eq!(decoded.msg_type, msg_type);
    }

    #[test]
    fn corrupted_checksum_fails(payload in proptest::collection::vec(any::<u8>(), 1..100)) {
        let frame = vcp_wire::frame::VCPFrame::new(0x0001, [0; 16], payload).unwrap();
        let mut encoded = frame.encode();
        // Flip a bit in the checksum area (last 4 bytes)
        let len = encoded.len();
        encoded[len - 1] ^= 0x01;
        prop_assert!(vcp_wire::frame::VCPFrame::decode(&encoded).is_err());
    }

    #[test]
    fn cbor_roundtrip_u64(value: u64) {
        let encoded = vcp_wire::codec::encode_cbor(&value).unwrap();
        let decoded: u64 = vcp_wire::codec::decode_cbor(&encoded).unwrap();
        prop_assert_eq!(decoded, value);
    }

    #[test]
    fn cbor_roundtrip_string(value in "[a-zA-Z0-9 ]{0,100}") {
        let encoded = vcp_wire::codec::encode_cbor(&value).unwrap();
        let decoded: String = vcp_wire::codec::decode_cbor(&encoded).unwrap();
        prop_assert_eq!(decoded, value);
    }

    #[test]
    fn version_negotiation_overlap_succeeds(
        common in 1u16..100,
        local_extra in 0u16..50,
        remote_extra in 0u16..50,
    ) {
        let local = vcp_wire::version::VersionHandshake {
            supported_versions: (common.saturating_sub(local_extra)..=common).collect(),
            implementation: "test".to_string(),
            impl_version: "1.0".to_string(),
        };
        let remote = vcp_wire::version::VersionHandshake {
            supported_versions: (common..=common.saturating_add(remote_extra)).collect(),
            implementation: "other".to_string(),
            impl_version: "2.0".to_string(),
        };
        let result = vcp_wire::version::negotiate_version(&local, &remote);
        prop_assert!(result.is_ok());
        let negotiated = result.unwrap();
        prop_assert_eq!(negotiated, common);
    }
}

// =====================================================================
// 6. Content-addressed ID properties
// =====================================================================

proptest! {
    #[test]
    fn audit_record_id_sensitivity(ts1 in 0u64..u64::MAX / 2, ts2 in 0u64..u64::MAX / 2) {
        prop_assume!(ts1 != ts2);

        let agent = vcp_types::identifiers::AgentId::new([1u8; 32]).unwrap();
        let exec = vcp_types::identifiers::ExecutionId::new([2u8; 32]).unwrap();

        let r1 = vcp_audit::record::AuditRecord::new(
            ts1, agent, exec, VerificationLevel::DVPVerified,
            true, 0.95, "test".to_string(), vec![],
        );
        let r2 = vcp_audit::record::AuditRecord::new(
            ts2, agent, exec, VerificationLevel::DVPVerified,
            true, 0.95, "test".to_string(), vec![],
        );
        prop_assert_ne!(r1.record_id, r2.record_id);
    }
}

// =====================================================================
// 7. Bekenstein bound properties
// =====================================================================

proptest! {
    #[test]
    fn bekenstein_bits_linear_in_params(params in 1u64..10_000_000_000u64, bits in 1u8..64) {
        let required = vcp_physics::bekenstein::compute_required_bits(params, bits);
        let expected = params as u128 * bits as u128;
        prop_assert_eq!(required, expected);
    }

    #[test]
    fn bekenstein_capacity_monotonic(
        required in 1u128..10_000_000_000u128,
        extra in 0u64..1_000_000u64,
    ) {
        let base_storage = (required / 8) as u64 + 1;
        let extra_storage = base_storage.saturating_add(extra);

        let passes_base = vcp_physics::bekenstein::verify_capacity(required, base_storage);
        let passes_extra = vcp_physics::bekenstein::verify_capacity(required, extra_storage);

        if passes_base {
            prop_assert!(passes_extra, "more storage should not reduce capacity");
        }
    }
}
