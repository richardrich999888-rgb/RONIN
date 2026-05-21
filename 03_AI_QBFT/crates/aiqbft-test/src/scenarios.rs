//! Pre-built integration test scenarios for AI-QBFT.
//!
//! Each scenario corresponds to an integration test from Section 9.2 of the spec.
//! These scenarios are designed to be run with the full node binary (Phase 3+),
//! but the logic is defined here so core-only tests can validate the setup.
//!
//! ## Scenarios
//!
//! | ID | Name | Phases |
//! |----|------|--------|
//! | IT-01 | Happy Path | Phase 3+ |
//! | IT-02 | Byzantine Leader | Phase 3+ |
//! | IT-03 | AI Service Crash | Phase 4+ |
//! | IT-04 | Reputation Manipulation | Phase 4+ |
//! | IT-05 | Mode Recovery | Phase 4+ |
//! | IT-06 | Genesis Ceremony E2E | Phase 3+ |
//! | IT-07 | Network Partition | Phase 3+ |
//! | IT-08 | PQC Forgery Attempt | Phase 3+ |

use crate::byzantine_sim::{ByzantineBehavior, ByzantineValidator};
use aiqbft_types::validator::ValidatorId;

/// Scenario descriptor for integration tests.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Unique scenario identifier (e.g., "IT-01").
    pub id: &'static str,
    /// Human-readable name.
    pub name: &'static str,
    /// Number of validators.
    pub validator_count: usize,
    /// Byzantine validator configurations.
    pub byzantine_validators: Vec<ByzantineValidator>,
    /// Number of blocks to finalize.
    pub target_blocks: u64,
    /// Whether AI service is available.
    pub ai_available: bool,
    /// Description of what the scenario tests.
    pub description: &'static str,
}

/// IT-01: Happy path. 4 validators, 0 faults.
/// Tests: Genesis G0-G3, 100 blocks in AI_AUGMENTED, all VAICs valid.
pub fn scenario_happy_path() -> Scenario {
    Scenario {
        id: "IT-01",
        name: "Happy Path",
        validator_count: 4,
        byzantine_validators: vec![],
        target_blocks: 100,
        ai_available: true,
        description: "4 honest validators, full genesis, 100 blocks in AI_AUGMENTED mode.",
    }
}

/// IT-02: Byzantine leader. 1/4 Byzantine.
/// Tests: Conflicting PRE_PREPAREs, VAIC mismatch, view change, safety preserved.
pub fn scenario_byzantine_leader() -> Scenario {
    Scenario {
        id: "IT-02",
        name: "Byzantine Leader",
        validator_count: 4,
        byzantine_validators: vec![ByzantineValidator::new(
            ValidatorId::from_index(0),
            ByzantineBehavior::Equivocating,
        )],
        target_blocks: 50,
        ai_available: true,
        description: "1 equivocating leader sends conflicting PRE_PREPAREs. Safety must hold.",
    }
}

/// IT-03: AI service crash.
/// Tests: Auto-degrade to SAFE, blocks continue.
pub fn scenario_ai_crash() -> Scenario {
    Scenario {
        id: "IT-03",
        name: "AI Service Crash",
        validator_count: 4,
        byzantine_validators: vec![],
        target_blocks: 50,
        ai_available: false, // AI killed mid-epoch
        description: "AI service killed mid-epoch. Auto-degrade to SAFE within 3 rounds.",
    }
}

/// IT-04: Reputation manipulation.
/// Tests: EBAI reduces ALPHA, entropy maintained.
pub fn scenario_reputation_manipulation() -> Scenario {
    Scenario {
        id: "IT-04",
        name: "Reputation Manipulation",
        validator_count: 4,
        byzantine_validators: vec![],
        target_blocks: 50,
        ai_available: true,
        description:
            "Adversary controls AI, sets extreme reputation scores. EBAI must reduce ALPHA.",
    }
}

/// IT-05: Mode recovery.
/// Tests: SAFE → AI_AUGMENTED after recovery conditions met.
pub fn scenario_mode_recovery() -> Scenario {
    Scenario {
        id: "IT-05",
        name: "Mode Recovery",
        validator_count: 4,
        byzantine_validators: vec![],
        target_blocks: 250, // Enough for recovery_epochs
        ai_available: true,
        description:
            "SAFE mode. AI restored. After recovery conditions + 2f+1 votes = AI_AUGMENTED.",
    }
}

/// IT-06: Genesis ceremony E2E.
/// Tests: Fresh deploy, G0-G3, fallback at each stage.
pub fn scenario_genesis_ceremony() -> Scenario {
    Scenario {
        id: "IT-06",
        name: "Genesis Ceremony E2E",
        validator_count: 4,
        byzantine_validators: vec![],
        target_blocks: 250,
        ai_available: true,
        description:
            "Fresh deploy. Full G0 → G1 → G2 → G3 genesis ceremony with staged activation.",
    }
}

/// IT-07: Network partition.
/// Tests: 3-node majority continues, partitioned catches up, no fork.
pub fn scenario_network_partition() -> Scenario {
    Scenario {
        id: "IT-07",
        name: "Network Partition",
        validator_count: 4,
        byzantine_validators: vec![ByzantineValidator::delayed(
            ValidatorId::from_index(3),
            ByzantineBehavior::Silent,
            10, // Partitioned after tick 10
        )],
        target_blocks: 50,
        ai_available: true,
        description: "3/4 partitioned from 1. Majority has quorum, continues. No fork.",
    }
}

/// IT-08: PQC forgery attempt.
/// Tests: Invalid Dilithium-3 sigs rejected, zero state changes.
pub fn scenario_pqc_forgery() -> Scenario {
    Scenario {
        id: "IT-08",
        name: "PQC Forgery Attempt",
        validator_count: 4,
        byzantine_validators: vec![ByzantineValidator::new(
            ValidatorId::from_index(0),
            ByzantineBehavior::ForgedSignature,
        )],
        target_blocks: 50,
        ai_available: true,
        description: "Inject invalid Dilithium-3 sigs. All rejected. No state transition.",
    }
}

/// Get all defined scenarios.
pub fn all_scenarios() -> Vec<Scenario> {
    vec![
        scenario_happy_path(),
        scenario_byzantine_leader(),
        scenario_ai_crash(),
        scenario_reputation_manipulation(),
        scenario_mode_recovery(),
        scenario_genesis_ceremony(),
        scenario_network_partition(),
        scenario_pqc_forgery(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_scenarios_defined() {
        let scenarios = all_scenarios();
        assert_eq!(scenarios.len(), 8);
        // Verify all IDs are unique
        let ids: Vec<&str> = scenarios.iter().map(|s| s.id).collect();
        for (i, id) in ids.iter().enumerate() {
            assert!(!ids[i + 1..].contains(id), "Duplicate scenario ID: {}", id);
        }
    }

    #[test]
    fn test_happy_path_no_byzantine() {
        let s = scenario_happy_path();
        assert!(s.byzantine_validators.is_empty());
        assert!(s.ai_available);
        assert_eq!(s.validator_count, 4);
    }

    #[test]
    fn test_byzantine_leader_has_equivocator() {
        let s = scenario_byzantine_leader();
        assert_eq!(s.byzantine_validators.len(), 1);
        assert_eq!(
            s.byzantine_validators[0].behavior,
            ByzantineBehavior::Equivocating
        );
    }
}
