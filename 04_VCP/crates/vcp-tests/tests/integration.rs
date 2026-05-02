//! Cross-crate integration tests for VCP v0.2.0.
//!
//! These tests exercise end-to-end flows spanning multiple crates,
//! verifying that the VCP pipeline works correctly when all components
//! are wired together.

use vcp_types::identifiers::{AgentId, ExecutionId};
use vcp_types::verification_level::VerificationLevel;

// =====================================================================
// Helper factories
// =====================================================================

fn make_agent(n: u8) -> AgentId {
    let mut bytes = [0u8; 32];
    bytes[0] = n;
    bytes[31] = 1;
    AgentId::new(bytes).expect("non-zero agent ID")
}

fn make_execution(n: u8) -> ExecutionId {
    let mut bytes = [0u8; 32];
    bytes[0] = n;
    bytes[31] = 2;
    ExecutionId::new(bytes).expect("non-zero execution ID")
}

// =====================================================================
// 1. Commitment pipeline
// =====================================================================

mod commitment_pipeline {
    use vcp_commitment::domain_sha256::commit_sha256;

    #[test]
    fn different_inputs_different_commitments() {
        let commit1 = commit_sha256("input", b"hello world").unwrap();
        let commit2 = commit_sha256("input", b"hello VCP").unwrap();
        assert_ne!(commit1, commit2);
    }

    #[test]
    fn different_domains_different_commitments() {
        let data = b"same data";
        let commit_input = commit_sha256("input", data).unwrap();
        let commit_output = commit_sha256("output", data).unwrap();
        assert_ne!(commit_input, commit_output);
    }

    #[test]
    fn commitment_is_deterministic() {
        let c1 = commit_sha256("model", b"test data").unwrap();
        let c2 = commit_sha256("model", b"test data").unwrap();
        assert_eq!(c1, c2);
    }

    #[test]
    fn commitment_domain_separated() {
        let data = b"model weights";
        let domains = ["input", "output", "model", "config", "checkpoint"];
        let commits: Vec<_> = domains
            .iter()
            .map(|d| commit_sha256(d, data).unwrap())
            .collect();
        for i in 0..commits.len() {
            for j in (i + 1)..commits.len() {
                assert_ne!(commits[i], commits[j]);
            }
        }
    }
}

// =====================================================================
// 2. Cascade algebra
// =====================================================================

mod cascade_verification {
    use super::*;
    use vcp_cascade::cascade::{CascadedProof, verify_cascade_structure};
    use vcp_cascade::hop::DelegationHop;

    fn make_hop(from: u8, to: u8, level: VerificationLevel, entropy: u64) -> DelegationHop {
        DelegationHop::new(
            make_agent(from),
            make_agent(to),
            level,
            [from ^ to; 32],
            entropy,
        )
        .unwrap()
    }

    #[test]
    fn cascade_preserves_weakest_link() {
        let chain = vec![
            make_hop(1, 2, VerificationLevel::FormallyProven, 100),
            make_hop(2, 3, VerificationLevel::CommitmentBound, 50),
            make_hop(3, 4, VerificationLevel::FormallyProven, 100),
        ];
        let proof = CascadedProof::build(chain, [0xAA; 32]).unwrap();
        assert_eq!(proof.composite_level(), VerificationLevel::CommitmentBound);
        assert!(verify_cascade_structure(&proof).unwrap());
    }

    #[test]
    fn cascade_entropy_accumulates() {
        let chain = vec![
            make_hop(1, 2, VerificationLevel::TEEAttested, 100),
            make_hop(2, 3, VerificationLevel::TEEAttested, 200),
            make_hop(3, 4, VerificationLevel::TEEAttested, 300),
        ];
        let proof = CascadedProof::build(chain, [0; 32]).unwrap();
        assert_eq!(proof.total_entropy(), 600);
    }

    #[test]
    fn cascade_single_hop_is_identity() {
        let chain = vec![make_hop(1, 2, VerificationLevel::DVPVerified, 42)];
        let proof = CascadedProof::build(chain, [0; 32]).unwrap();
        assert_eq!(proof.composite_level(), VerificationLevel::DVPVerified);
        assert!(verify_cascade_structure(&proof).unwrap());
    }
}

// =====================================================================
// 3. Physics verification stack
// =====================================================================

mod physics_integration {
    use vcp_physics::constants::{BOLTZMANN_K, LN_2, PLANCK_H};
    use vcp_physics::landauer;
    use vcp_physics::stack::{verify_physics_stack, PhysicsStackInput};

    #[test]
    fn landauer_floor_is_fundamental_limit() {
        let ops = landauer::compute_model_irrev_ops(7_000_000_000, 512, 16);
        let floor = landauer::compute_landauer_floor(ops, 300.0).unwrap();
        let expected = ops as f64 * BOLTZMANN_K * 300.0 * LN_2;
        assert!((floor - expected).abs() / expected < 1e-6);
    }

    #[test]
    fn margolus_levitin_bounds_computation_rate() {
        let energy = 100.0;
        let ml_max = 4.0 * energy / PLANCK_H;
        let result = vcp_physics::margolus_levitin::compute_ml_ceiling(energy).unwrap();
        assert!((result - ml_max).abs() / ml_max < 1e-6);
    }

    #[test]
    fn physics_stack_empty_is_zero_confidence() {
        let result = verify_physics_stack(&PhysicsStackInput::default()).unwrap();
        assert_eq!(result.layers_available, 0);
        assert_eq!(result.composite_confidence, 0.0);
    }

    #[test]
    fn entropy_arrow_catches_reversal() {
        let input = PhysicsStackInput {
            entropy_values: Some(vec![10.0, 5.0, 8.0]),
            ..PhysicsStackInput::default()
        };
        assert!(!verify_physics_stack(&input).unwrap().entropy_verified);
    }

    #[test]
    fn bekenstein_sufficient_storage() {
        let input = PhysicsStackInput {
            model_params: Some(70_000_000_000),
            precision_bits: Some(16),
            available_storage_bytes: Some(2_000_000_000_000),
            ..PhysicsStackInput::default()
        };
        assert!(verify_physics_stack(&input).unwrap().capacity_verified);
    }

    #[test]
    fn bekenstein_insufficient_storage() {
        let input = PhysicsStackInput {
            model_params: Some(70_000_000_000),
            precision_bits: Some(16),
            available_storage_bytes: Some(100_000_000_000),
            ..PhysicsStackInput::default()
        };
        assert!(!verify_physics_stack(&input).unwrap().capacity_verified);
    }

    #[test]
    fn shannon_minimum_proof_size() {
        let min_size = vcp_physics::shannon::compute_min_proof_size(
            2.0_f64.powi(-128),
            2.0_f64.powi(-128),
        )
        .unwrap();
        assert_eq!(min_size, 256);
    }
}

// =====================================================================
// 4. Wire protocol
// =====================================================================

mod wire_integration {
    use serde::{Deserialize, Serialize};
    use vcp_wire::codec::{decode_cbor, encode_cbor};
    use vcp_wire::frame::VCPFrame;
    use vcp_wire::messages;
    use vcp_wire::version::{negotiate_version, VersionHandshake};

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct VerificationRequest {
        agent_id: Vec<u8>,
        level: u8,
        nonce: u64,
    }

    #[test]
    fn encode_cbor_into_frame_and_back() {
        let request = VerificationRequest {
            agent_id: vec![1u8; 32],
            level: 3,
            nonce: 42,
        };
        let payload = encode_cbor(&request).unwrap();
        let frame = VCPFrame::new(messages::MSG_VTASK_SUBMIT, [0xAA; 16], payload).unwrap();
        let decoded_frame = VCPFrame::decode(&frame.encode()).unwrap();
        let decoded: VerificationRequest = decode_cbor(&decoded_frame.payload).unwrap();
        assert_eq!(decoded, request);
        assert_eq!(decoded_frame.msg_type, messages::MSG_VTASK_SUBMIT);
    }

    #[test]
    fn all_message_types_roundtrip_through_frame() {
        for &msg_type in messages::ALL_MESSAGE_TYPES {
            let payload = encode_cbor(&msg_type).unwrap();
            let frame = VCPFrame::new(msg_type, [0; 16], payload).unwrap();
            let decoded = VCPFrame::decode(&frame.encode()).unwrap();
            assert_eq!(decoded.msg_type, msg_type);
        }
    }

    #[test]
    fn version_negotiation_picks_highest_common() {
        let local = VersionHandshake {
            supported_versions: vec![0x0001, 0x0002, 0x0003],
            implementation: "test".to_string(),
            impl_version: "1.0".to_string(),
        };
        let remote = VersionHandshake {
            supported_versions: vec![0x0002, 0x0003, 0x0004, 0x0005],
            implementation: "other".to_string(),
            impl_version: "2.0".to_string(),
        };
        assert_eq!(negotiate_version(&local, &remote).unwrap(), 0x0003);
    }

    #[test]
    fn version_negotiation_fails_when_disjoint() {
        let local = VersionHandshake {
            supported_versions: vec![0x0001, 0x0002],
            implementation: "test".to_string(),
            impl_version: "1.0".to_string(),
        };
        let remote = VersionHandshake {
            supported_versions: vec![0x0003, 0x0004],
            implementation: "other".to_string(),
            impl_version: "2.0".to_string(),
        };
        assert!(negotiate_version(&local, &remote).is_err());
    }
}

// =====================================================================
// 5. Audit trail
// =====================================================================

mod audit_integration {
    use super::*;
    use vcp_audit::compliance::ComplianceFramework;
    use vcp_audit::query::AuditQuery;
    use vcp_audit::record::AuditRecord;
    use vcp_audit::storage::{AuditStorage, InMemoryAuditStorage};

    #[test]
    fn store_query_delete_lifecycle() {
        let mut storage = InMemoryAuditStorage::new();
        let record = AuditRecord::new(
            1_000_000, make_agent(1), make_execution(1),
            VerificationLevel::DVPVerified, true, 0.95,
            "test".to_string(), vec![ComplianceFramework::GDPR],
        );
        let id = record.record_id;
        storage.store(record).unwrap();

        let results = storage
            .query(&AuditQuery::new().with_framework(ComplianceFramework::GDPR))
            .unwrap();
        assert_eq!(results.len(), 1);

        storage.delete(&id, 2026, 2026).unwrap();
        assert_eq!(storage.count(), 0);
    }

    #[test]
    fn hipaa_retention_enforced() {
        let mut storage = InMemoryAuditStorage::new();
        let record = AuditRecord::new(
            1_000_000, make_agent(1), make_execution(1),
            VerificationLevel::CheckpointVerified, true, 0.8,
            "hipaa".to_string(), vec![ComplianceFramework::HIPAA],
        );
        let id = record.record_id;
        storage.store(record).unwrap();

        assert!(storage.delete(&id, 2025, 2020).is_err());
        storage.delete(&id, 2027, 2020).unwrap();
        assert_eq!(storage.count(), 0);
    }

    #[test]
    fn fda_records_are_immutable() {
        let mut storage = InMemoryAuditStorage::new();
        let record = AuditRecord::new(
            1_000_000, make_agent(1), make_execution(1),
            VerificationLevel::TEEAttested, true, 0.99,
            "fda".to_string(), vec![ComplianceFramework::FDA_21CFR11],
        );
        let id = record.record_id;
        storage.store(record).unwrap();
        assert!(storage.delete(&id, 2126, 2026).is_err());
    }

    #[test]
    fn multiple_frameworks_enforces_strictest() {
        let mut storage = InMemoryAuditStorage::new();
        let record = AuditRecord::new(
            1_000_000, make_agent(1), make_execution(1),
            VerificationLevel::DVPVerified, true, 0.9,
            "multi".to_string(),
            vec![ComplianceFramework::GDPR, ComplianceFramework::FDA_21CFR11],
        );
        let id = record.record_id;
        storage.store(record).unwrap();
        assert!(storage.delete(&id, 2026, 2026).is_err());
    }

    #[test]
    fn query_by_pass_fail() {
        let mut storage = InMemoryAuditStorage::new();
        storage
            .store(AuditRecord::new(
                1_000_000, make_agent(1), make_execution(1),
                VerificationLevel::DVPVerified, true, 0.95,
                "pass".to_string(), vec![],
            ))
            .unwrap();
        storage
            .store(AuditRecord::new(
                2_000_000, make_agent(2), make_execution(2),
                VerificationLevel::CommitmentBound, false, 0.0,
                "fail".to_string(), vec![],
            ))
            .unwrap();

        assert_eq!(storage.query(&AuditQuery::new().with_passed(true)).unwrap().len(), 1);
        assert_eq!(storage.query(&AuditQuery::new().with_passed(false)).unwrap().len(), 1);
    }
}

// =====================================================================
// 6. Verifier orchestrator
// =====================================================================

mod verifier_integration {
    use super::*;
    use vcp_verifier::{negotiate_level, OrchestratorConfig, VCPOrchestrator, VerificationBundle};

    #[test]
    fn negotiate_then_verify_l0() {
        let level = negotiate_level(
            VerificationLevel::SelfReported,
            VerificationLevel::FormallyProven,
            None,
        )
        .unwrap();
        assert_eq!(level, VerificationLevel::SelfReported);

        let orch = VCPOrchestrator::new(OrchestratorConfig::default());
        let bundle = VerificationBundle::new(
            make_agent(1), make_execution(1), VerificationLevel::SelfReported,
        );
        assert!(orch.verify(&bundle, 1_000_000).unwrap().passed);
    }

    #[test]
    fn negotiate_then_verify_l2() {
        let orch = VCPOrchestrator::new(OrchestratorConfig::default());
        let mut bundle = VerificationBundle::new(
            make_agent(1), make_execution(1), VerificationLevel::CheckpointVerified,
        );
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32], [0x22; 32]]);
        bundle.cmdag_root = Some([0xDD; 32]);

        let outcome = orch.verify(&bundle, 1_000_000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::CheckpointVerified);
    }

    #[test]
    fn governance_mandate_overrides_requester() {
        let config = OrchestratorConfig {
            governance_mandate: Some(VerificationLevel::DVPVerified),
            ..OrchestratorConfig::default()
        };
        let orch = VCPOrchestrator::new(config);
        let bundle = VerificationBundle::new(
            make_agent(1), make_execution(1), VerificationLevel::SelfReported,
        );
        let outcome = orch.verify(&bundle, 1_000_000).unwrap();
        assert!(!outcome.passed);
        assert_eq!(outcome.level_results.len(), 4);
    }

    #[test]
    fn provider_max_limits_negotiation() {
        let config = OrchestratorConfig {
            provider_max_level: VerificationLevel::CommitmentBound,
            ..OrchestratorConfig::default()
        };
        let orch = VCPOrchestrator::new(config);
        let bundle = VerificationBundle::new(
            make_agent(1), make_execution(1), VerificationLevel::TEEAttested,
        );
        assert!(orch.verify(&bundle, 1_000_000).is_err());
    }

    #[test]
    fn full_pipeline_l5() {
        let orch = VCPOrchestrator::new(OrchestratorConfig::default());
        let mut bundle = VerificationBundle::new(
            make_agent(1), make_execution(1), VerificationLevel::FormallyProven,
        );
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 5]);
        bundle.reexecution_count = Some(5);
        bundle.tee_report = Some(vec![0xDE, 0xAD, 0xBE, 0xEF]);
        bundle.tee_platform = Some("SGX".to_string());
        bundle.zk_proof = Some(vec![0x01, 0x02, 0x03, 0x04]);
        bundle.verification_key_id = Some([0xFF; 32]);

        let outcome = orch.verify(&bundle, 1_000_000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::FormallyProven);
        assert_eq!(outcome.level_results.len(), 6);
    }
}

// =====================================================================
// 7. Escalation
// =====================================================================

mod escalation_integration {
    use vcp_escalation::anomaly::{AnomalyEvent, AnomalyIndicator};
    use vcp_escalation::escalation::{evaluate_escalation, AVEConfig};
    use vcp_types::verification_level::VerificationLevel;

    #[test]
    fn anomaly_escalates_to_higher_level() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::EntropyDeviation,
            VerificationLevel::CommitmentBound,
            "entropy anomaly".to_string(),
            0.1, 1.0, 10.0,
        );
        let esc = evaluate_escalation(&event, VerificationLevel::CommitmentBound, &AVEConfig::default());
        assert!(esc.is_some());
        assert!(esc.unwrap().escalated_level() > VerificationLevel::CommitmentBound);
    }

    #[test]
    fn no_escalation_when_metric_in_range() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::TimingAnomaly,
            VerificationLevel::SelfReported,
            "normal".to_string(),
            5.0, 1.0, 10.0,
        );
        assert!(evaluate_escalation(&event, VerificationLevel::DVPVerified, &AVEConfig::default()).is_none());
    }
}

// =====================================================================
// 8. DVP
// =====================================================================

mod dvp_integration {
    use vcp_differential::verification::analyze_executions;

    #[test]
    fn identical_distributions_are_consistent() {
        let dists = vec![vec![0.5, 0.3, 0.2]; 3];
        let (kl, rho) = analyze_executions(&dists).unwrap();
        assert!(kl < 0.001);
        assert!((rho - 1.0).abs() < 0.001);
    }

    #[test]
    fn divergent_distributions_detected() {
        let dists = vec![
            vec![0.9, 0.05, 0.05],
            vec![0.05, 0.9, 0.05],
            vec![0.05, 0.05, 0.9],
        ];
        let (kl, _) = analyze_executions(&dists).unwrap();
        assert!(kl > 0.5);
    }
}

// =====================================================================
// 9. Content-addressed IDs
// =====================================================================

mod content_addressing {
    use super::*;
    use vcp_audit::record::AuditRecord;
    use vcp_cascade::cascade::CascadedProof;
    use vcp_cascade::hop::DelegationHop;

    #[test]
    fn audit_record_id_is_deterministic() {
        let r1 = AuditRecord::new(
            1_000_000, make_agent(1), make_execution(1),
            VerificationLevel::DVPVerified, true, 0.95, "test".to_string(), vec![],
        );
        let r2 = AuditRecord::new(
            1_000_000, make_agent(1), make_execution(1),
            VerificationLevel::DVPVerified, true, 0.95, "test".to_string(), vec![],
        );
        assert_eq!(r1.record_id, r2.record_id);
    }

    #[test]
    fn different_data_different_ids() {
        let r1 = AuditRecord::new(
            1_000_000, make_agent(1), make_execution(1),
            VerificationLevel::DVPVerified, true, 0.95, "test".to_string(), vec![],
        );
        let r2 = AuditRecord::new(
            2_000_000, make_agent(1), make_execution(1),
            VerificationLevel::DVPVerified, true, 0.95, "test".to_string(), vec![],
        );
        assert_ne!(r1.record_id, r2.record_id);
    }

    #[test]
    fn cascade_id_is_content_addressed() {
        let hop = DelegationHop::new(
            make_agent(1), make_agent(2),
            VerificationLevel::TEEAttested, [0xAA; 32], 100,
        )
        .unwrap();
        let p1 = CascadedProof::build(vec![hop.clone()], [0; 32]).unwrap();
        let p2 = CascadedProof::build(vec![hop], [0; 32]).unwrap();
        assert_eq!(p1.cascade_id(), p2.cascade_id());
    }
}

// =====================================================================
// 10. Cross-crate type consistency
// =====================================================================

mod type_consistency {
    use super::*;

    #[test]
    fn verification_level_ordering_consistent() {
        let levels = [
            VerificationLevel::SelfReported,
            VerificationLevel::CommitmentBound,
            VerificationLevel::CheckpointVerified,
            VerificationLevel::DVPVerified,
            VerificationLevel::TEEAttested,
            VerificationLevel::FormallyProven,
        ];
        for i in 0..levels.len() - 1 {
            assert!(levels[i] < levels[i + 1]);
            assert!(levels[i].base_trust() < levels[i + 1].base_trust());
        }
    }

    #[test]
    fn agent_id_bytes_preserved() {
        let agent = make_agent(42);
        assert_eq!(agent.as_bytes()[0], 42);
        assert_eq!(agent.as_bytes()[31], 1);
    }

    #[test]
    fn verification_level_u8_roundtrip_all() {
        for code in 0..=5u8 {
            let level = VerificationLevel::from_u8(code).unwrap();
            assert_eq!(level.as_u8(), code);
        }
    }

    #[test]
    fn verification_level_invalid_code_rejected() {
        assert!(VerificationLevel::from_u8(6).is_err());
        assert!(VerificationLevel::from_u8(255).is_err());
    }
}
