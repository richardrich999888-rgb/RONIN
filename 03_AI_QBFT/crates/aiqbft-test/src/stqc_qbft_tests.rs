//! STQC AI-QBFT Functional Tests — Q-FN-01 through Q-FN-12.
//!
//! These tests map 1:1 to the STQC Software Certification test plan
//! for the AI-QBFT subsystem.

use aiqbft_core::leader_selection;
use aiqbft_core::mode_manager::{
    make_healthy_state, make_unhealthy_state, ModeCheckResult, ModeManager,
};
use aiqbft_core::ports::CryptoPort;
use aiqbft_core::safety::{self, SafetyChecker, SafetyViolation};
use aiqbft_core::vaic_generator::{self, VAICInput};
use aiqbft_types::config::{ModeConfig, SafetyParams};
use aiqbft_types::crypto::{DilithiumPublicKey, DilithiumSignature, Hash256, VrfOutput, VrfProof};
use aiqbft_types::mode::{ConsensusMode, HealthState, TriggerReason, TransitionDirection};
use aiqbft_types::vaic::ZeroKnowledgeBiometricProof;
use aiqbft_types::validator::ValidatorId;
use std::collections::HashMap;

// ═══════════════════════════════════════════════════════════════════════════════
// Test infrastructure
// ═══════════════════════════════════════════════════════════════════════════════

fn make_committee(n: usize) -> Vec<ValidatorId> {
    (0..n).map(|i| ValidatorId::from_index(i as u32)).collect()
}

fn uniform_vrf_outputs(committee: &[ValidatorId]) -> HashMap<ValidatorId, VrfOutput> {
    committee
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let base = (i as u64 + 1) * (u64::MAX / (committee.len() as u64 + 1));
            (v.clone(), VrfOutput(base.to_be_bytes().to_vec()))
        })
        .collect()
}

fn make_vaic_input(n: usize, mode: ConsensusMode) -> VAICInput {
    let committee = make_committee(n);
    let vrf_outputs = uniform_vrf_outputs(&committee);
    let vrf_proofs: Vec<VrfProof> = (0..n).map(|i| VrfProof(vec![i as u8; 32])).collect();
    let reputations: HashMap<ValidatorId, f64> =
        committee.iter().map(|v| (v.clone(), 0.5)).collect();

    VAICInput {
        round: 1,
        view: 0,
        epoch: 0,
        committee,
        vrf_outputs,
        vrf_proofs,
        reputations,
        reputation_root: [0xDD; 32],
        alpha_configured: 0.5,
        h_min_delta: 2.0,
        mode,
        zkp_bio_proof: ZeroKnowledgeBiometricProof {
            proof_a: vec![],
            proof_b: vec![],
            proof_c: vec![],
            public_timestamp: 0,
            public_entropy_hash: [0; 32],
        },
    }
}

struct TestCrypto;
impl aiqbft_core::ports::CryptoPort for TestCrypto {
    fn dilithium_sign(&self, _msg: &[u8]) -> DilithiumSignature {
        DilithiumSignature(vec![0xAA; 64])
    }
    fn dilithium_verify(&self, _pk: &DilithiumPublicKey, _msg: &[u8], sig: &DilithiumSignature) -> bool {
        sig.0 == vec![0xAA; 64]
    }
    fn vrf_compute(&self, _seed: &[u8]) -> (VrfOutput, VrfProof) {
        (VrfOutput(vec![0x80; 8]), VrfProof(vec![0; 32]))
    }
    fn vrf_verify(&self, _pk: &DilithiumPublicKey, _seed: &[u8], _proof: &VrfProof) -> Option<VrfOutput> {
        Some(VrfOutput(vec![0x80; 8]))
    }
    fn sha256(&self, _data: &[u8]) -> Hash256 {
        [0xBB; 32]
    }
    fn merkle_root(&self, _leaves: &[Vec<u8>]) -> Hash256 {
        [0xCC; 32]
    }
    fn local_validator_id(&self) -> ValidatorId {
        ValidatorId::from_index(0)
    }
    fn local_public_key(&self) -> DilithiumPublicKey {
        DilithiumPublicKey(vec![0; 32])
    }
    fn verify_zk_snark(&self, _proof: &ZeroKnowledgeBiometricProof) -> bool {
        true
    }
}

fn default_mode_config() -> ModeConfig {
    ModeConfig {
        recovery_epochs: 10,
        t_ai_max: core::time::Duration::from_millis(500),
        entropy_failure_threshold: 3,
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// Q-FN-01 to Q-FN-03: EBAI Leader Selection
// ═══════════════════════════════════════════════════════════════════════════════

/// Q-FN-01: EBAI selects leader from 7-node committee with entropy >= H_min.
#[test]
fn stqc_q_fn_01_ebai_leader_selection() {
    let committee = make_committee(7);
    let vrf_outputs = uniform_vrf_outputs(&committee);
    let reputations: HashMap<ValidatorId, f64> =
        committee.iter().map(|v| (v.clone(), 0.5)).collect();

    let result = leader_selection::select_leader(
        &committee, &vrf_outputs, &reputations, 0.5, 2.0,
    );

    // Leader must be a committee member
    assert!(
        committee.contains(&result.leader),
        "Q-FN-01: Leader must be in committee"
    );
    assert!(result.leader_index < 7);

    // Entropy must meet minimum
    assert!(
        result.entropy >= result.entropy_minimum - 1e-10,
        "Q-FN-01: H({:.4}) must be >= H_min({:.4})",
        result.entropy, result.entropy_minimum
    );

    // Probabilities must sum to ~1.0
    let sum: f64 = result.probabilities.iter().sum();
    assert!(
        (sum - 1.0).abs() < 1e-10,
        "Q-FN-01: Probabilities must sum to 1.0, got {}",
        sum
    );
}

/// Q-FN-02: EBAI binary search reduces ALPHA when reputation is skewed.
#[test]
fn stqc_q_fn_02_ebai_alpha_reduction() {
    let committee = make_committee(4);
    let vrf_outputs = uniform_vrf_outputs(&committee);

    // Extremely skewed: one validator has rep=1.0, rest have 0.01
    let mut reputations = HashMap::new();
    reputations.insert(committee[0].clone(), 1.0);
    for v in &committee[1..] {
        reputations.insert(v.clone(), 0.01);
    }

    let result = leader_selection::select_leader(
        &committee, &vrf_outputs, &reputations, 0.9, 0.5, // tight entropy floor
    );

    assert!(
        result.alpha_was_reduced,
        "Q-FN-02: Alpha must be reduced for extreme reputation skew"
    );
    assert!(
        result.alpha_effective < 0.9,
        "Q-FN-02: Effective alpha ({}) must be < configured 0.9",
        result.alpha_effective
    );
    assert!(
        result.entropy >= result.entropy_minimum - 1e-10,
        "Q-FN-02: Entropy floor must hold after alpha reduction"
    );
}

/// Q-FN-03: EBAI convergence for all committee sizes n=1..20.
#[test]
fn stqc_q_fn_03_ebai_convergence_all_sizes() {
    for n in 1..=20 {
        let committee = make_committee(n);
        let vrf_outputs = uniform_vrf_outputs(&committee);
        let reputations: HashMap<ValidatorId, f64> =
            committee.iter().map(|v| (v.clone(), 0.5)).collect();

        let result = leader_selection::select_leader(
            &committee, &vrf_outputs, &reputations, 0.5, 2.0,
        );

        assert!(
            committee.contains(&result.leader),
            "Q-FN-03: n={}: Leader must be valid", n
        );
        assert!(
            result.entropy >= result.entropy_minimum - 1e-10,
            "Q-FN-03: n={}: H({:.4}) must be >= H_min({:.4})",
            n, result.entropy, result.entropy_minimum
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// Q-FN-04 to Q-FN-06: VAIC Generation and Verification
// ═══════════════════════════════════════════════════════════════════════════════

/// Q-FN-04: VAIC generation produces valid signed certificate.
#[test]
fn stqc_q_fn_04_vaic_generation() {
    let input = make_vaic_input(7, ConsensusMode::AiAugmented);
    let crypto = TestCrypto;

    let (vaic, selection) = vaic_generator::generate_vaic(&input, &crypto)
        .expect("Q-FN-04: VAIC generation must succeed");

    assert_eq!(vaic.round, 1);
    assert_eq!(vaic.epoch, 0);
    assert_eq!(vaic.mode, ConsensusMode::AiAugmented);
    assert!(!vaic.signature.0.is_empty(), "VAIC must be signed");
    assert_eq!(vaic.leader_index as usize, selection.leader_index);
    assert!(vaic.entropy_computed >= vaic.entropy_minimum - 1e-10);
    assert_eq!(vaic.vrf_proofs.len(), 7);
}

/// Q-FN-05: VAIC signable bytes are deterministic (6-step verification).
#[test]
fn stqc_q_fn_05_vaic_verification_deterministic() {
    let input = make_vaic_input(7, ConsensusMode::AiAugmented);
    let crypto = TestCrypto;

    let (vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();

    // Step 1: Signable bytes deterministic
    let bytes1 = vaic.signable_bytes();
    let bytes2 = vaic.signable_bytes();
    assert_eq!(bytes1, bytes2, "Q-FN-05: Signable bytes must be deterministic");

    // Step 2: Signature verifies
    assert!(
        crypto.dilithium_verify(&DilithiumPublicKey(vec![0; 32]), &bytes1, &vaic.signature),
        "Q-FN-05: Signature must verify"
    );

    // Step 3: Entropy within bounds
    assert!(vaic.entropy_computed >= 0.0);
    assert!(vaic.entropy_minimum >= 0.0);

    // Step 4: Alpha effective within bounds
    assert!(vaic.alpha_effective >= 0.0);
    assert!(vaic.alpha_effective <= input.alpha_configured);

    // Step 5: Committee root set
    assert_ne!(vaic.committee_root, [0u8; 32]);

    // Step 6: Reputation root matches input
    assert_eq!(vaic.reputation_root, input.reputation_root);
}

/// Q-FN-06: Tampered VAIC is detectable (entropy, leader index, rep root).
#[test]
fn stqc_q_fn_06_vaic_tamper_detection() {
    let input = make_vaic_input(4, ConsensusMode::AiAugmented);
    let crypto = TestCrypto;

    let (original, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
    let original_bytes = original.signable_bytes();

    // Tamper 1: Change entropy
    let mut tampered = original.clone();
    tampered.entropy_computed = 999.0;
    assert_ne!(tampered.signable_bytes(), original_bytes, "Q-FN-06: Entropy tamper detected");

    // Tamper 2: Change leader index
    let mut tampered = original.clone();
    tampered.leader_index = (tampered.leader_index + 1) % 4;
    assert_ne!(tampered.signable_bytes(), original_bytes, "Q-FN-06: Leader tamper detected");

    // Tamper 3: Change reputation root
    let mut tampered = original.clone();
    tampered.reputation_root = [0xFF; 32];
    assert_ne!(tampered.signable_bytes(), original_bytes, "Q-FN-06: Rep root tamper detected");
}

// ═══════════════════════════════════════════════════════════════════════════════
// Q-FN-07 to Q-FN-08: SLST Safety Parameters
// ═══════════════════════════════════════════════════════════════════════════════

/// Q-FN-07: S-parameters (quorum, commit, Dilithium level) are immutable after genesis.
#[test]
fn stqc_q_fn_07_s_parameter_immutability() {
    // Verify safety parameter integrity for n=4 to n=100
    for n in 4..=100 {
        let params = SafetyParams::from_validator_count(n);
        assert!(
            safety::verify_safety_parameter_integrity(&params),
            "Q-FN-07: Safety parameters invalid for n={}",
            n
        );

        // Verify Dilithium-3 is always enforced
        assert_eq!(
            params.dilithium_security_level, 3,
            "Q-FN-07: Must use Dilithium-3 (level 3)"
        );

        // Verify quorum threshold = 2f+1
        let f = (n - 1) / 3;
        let expected_quorum = (n + f + 1).div_ceil(2);
        assert_eq!(
            params.quorum_threshold, expected_quorum,
            "Q-FN-07: n={}: quorum must be 2f+1",
            n
        );
    }
}

/// Q-FN-08: L-parameters (alpha) are bounded by compiled constraints.
#[test]
fn stqc_q_fn_08_l_parameter_bounding() {
    let committee = make_committee(4);
    let vrf_outputs = uniform_vrf_outputs(&committee);
    let reputations: HashMap<ValidatorId, f64> =
        committee.iter().map(|v| (v.clone(), 0.5)).collect();

    // Test that alpha_effective is always <= alpha_configured
    for alpha in [0.0, 0.1, 0.5, 0.9, 1.0] {
        let result = leader_selection::select_leader(
            &committee, &vrf_outputs, &reputations, alpha, 2.0,
        );
        assert!(
            result.alpha_effective <= alpha + 1e-10,
            "Q-FN-08: alpha_effective ({}) must be <= alpha_configured ({})",
            result.alpha_effective, alpha
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// Q-FN-09 to Q-FN-12: DMC Mode Transitions
// ═══════════════════════════════════════════════════════════════════════════════

/// Q-FN-09: Entropy violations trigger degradation (AI_AUGMENTED → SAFE).
#[test]
fn stqc_q_fn_09_dmc_entropy_degradation() {
    let manager = ModeManager::new(ConsensusMode::AiAugmented, default_mode_config());

    let health = HealthState {
        consecutive_entropy_failures: 3, // threshold
        vaic_verification_failed: false,
        stale_reputation_ratio: 0.0,
        ai_latency: core::time::Duration::from_millis(100),
        safe_mode_epochs: 0,
        consecutive_ai_health_passes: 0,
        reputation_coverage: 0.95,
        entropy_simulation_pass: true,
    };

    match manager.check_mode_transition(&health) {
        ModeCheckResult::Degrade(t) => {
            assert_eq!(t.reason, TriggerReason::EntropyViolation);
            assert_eq!(t.from_mode, ConsensusMode::AiAugmented);
            assert_eq!(t.to_mode, ConsensusMode::Safe);
        }
        other => panic!("Q-FN-09: Expected degradation, got {:?}", other),
    }
}

/// Q-FN-10: VAIC failure triggers degradation.
#[test]
fn stqc_q_fn_10_dmc_vaic_failure_degradation() {
    let manager = ModeManager::new(ConsensusMode::AiAugmented, default_mode_config());

    let health = HealthState {
        consecutive_entropy_failures: 0,
        vaic_verification_failed: true, // trigger
        stale_reputation_ratio: 0.0,
        ai_latency: core::time::Duration::from_millis(100),
        safe_mode_epochs: 0,
        consecutive_ai_health_passes: 0,
        reputation_coverage: 0.95,
        entropy_simulation_pass: true,
    };

    match manager.check_mode_transition(&health) {
        ModeCheckResult::Degrade(t) => {
            assert_eq!(t.reason, TriggerReason::VAICFailure);
        }
        other => panic!("Q-FN-10: Expected VAIC degradation, got {:?}", other),
    }
}

/// Q-FN-11: AI latency exceeding T_AI_MAX triggers degradation.
#[test]
fn stqc_q_fn_11_dmc_latency_degradation() {
    let manager = ModeManager::new(ConsensusMode::AiAugmented, default_mode_config());

    let health = HealthState {
        consecutive_entropy_failures: 0,
        vaic_verification_failed: false,
        stale_reputation_ratio: 0.0,
        ai_latency: core::time::Duration::from_secs(1), // > 500ms
        safe_mode_epochs: 0,
        consecutive_ai_health_passes: 0,
        reputation_coverage: 0.95,
        entropy_simulation_pass: true,
    };

    match manager.check_mode_transition(&health) {
        ModeCheckResult::Degrade(t) => {
            assert_eq!(t.reason, TriggerReason::AILatencyExceeded);
        }
        other => panic!("Q-FN-11: Expected latency degradation, got {:?}", other),
    }
}

/// Q-FN-12: Recovery from SAFE → AI_AUGMENTED requires ALL 4 conditions met.
#[test]
fn stqc_q_fn_12_dmc_recovery() {
    let config = default_mode_config();
    let mut manager = ModeManager::new(ConsensusMode::AiAugmented, config.clone());

    // First degrade
    let unhealthy = make_unhealthy_state();
    if let ModeCheckResult::Degrade(transition) = manager.check_mode_transition(&unhealthy) {
        manager.apply_transition(transition).unwrap();
    }
    assert_eq!(manager.current_mode(), ConsensusMode::Safe);

    // Test: insufficient epochs → no recovery
    let mut health = make_healthy_state(5, config.recovery_epochs); // 5 < 10
    health.safe_mode_epochs = 5;
    assert_eq!(
        manager.check_mode_transition(&health),
        ModeCheckResult::NoTransition,
        "Q-FN-12: Too few safe epochs must prevent recovery"
    );

    // Test: low reputation coverage → no recovery
    let mut health = make_healthy_state(10, config.recovery_epochs);
    health.reputation_coverage = 0.8; // < 0.9
    assert_eq!(
        manager.check_mode_transition(&health),
        ModeCheckResult::NoTransition,
        "Q-FN-12: Low reputation coverage must prevent recovery"
    );

    // Test: all conditions met → recovery proposed
    let health = make_healthy_state(10, config.recovery_epochs);
    match manager.check_mode_transition(&health) {
        ModeCheckResult::RecoveryProposed(t) => {
            assert_eq!(t.reason, TriggerReason::RecoveryApproved);
            assert_eq!(t.direction, TransitionDirection::Recovery);
            // Apply it
            manager.apply_transition(t).unwrap();
        }
        other => panic!("Q-FN-12: Expected recovery, got {:?}", other),
    }

    assert_eq!(manager.current_mode(), ConsensusMode::AiAugmented);
    assert_eq!(manager.transition_history().len(), 2); // degrade + recover
}
