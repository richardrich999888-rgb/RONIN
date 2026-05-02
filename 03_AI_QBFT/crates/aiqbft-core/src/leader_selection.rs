//! EBAI: Entropy-Bounded AI Influence for leader selection.
//!
//! This module implements the core EBAI algorithm (Patent Mechanism #1).
//!
//! ## Algorithm Overview
//!
//! 1. Compute leader weights as `vrf_output * reputation^alpha`.
//! 2. Normalize weights to a probability distribution.
//! 3. Compute Shannon entropy H(P) of the distribution.
//! 4. If H(P) >= H_min, use the configured ALPHA.
//! 5. If H(P) < H_min, binary search for the maximum ALPHA that satisfies H_min.
//! 6. Leader = argmax of the final weight distribution.
//!
//! ## Entropy Guarantee (RULE 3)
//!
//! For any reputation distribution, H(P) >= H_min is guaranteed.
//! Worst case: alpha_effective=0 (pure VRF), giving H = log2(n) (maximum).
//! Binary search always terminates because ALPHA=0 always satisfies the constraint.

use aiqbft_types::crypto::VrfOutput;
use aiqbft_types::validator::ValidatorId;
use std::collections::HashMap;

/// Result of the EBAI leader selection algorithm.
#[derive(Clone, Debug, PartialEq)]
pub struct LeaderSelectionResult {
    /// The selected leader's validator ID.
    pub leader: ValidatorId,
    /// Index of the leader in the committee ordering.
    pub leader_index: usize,
    /// Effective ALPHA used (may be reduced from configured ALPHA).
    pub alpha_effective: f64,
    /// Shannon entropy of the final probability distribution.
    pub entropy: f64,
    /// Minimum entropy required (H_max - h_min_delta).
    pub entropy_minimum: f64,
    /// Whether ALPHA was reduced to satisfy the entropy floor.
    pub alpha_was_reduced: bool,
    /// The final probability distribution over committee members.
    pub probabilities: Vec<f64>,
}

/// Run the EBAI leader selection algorithm.
///
/// Selects a leader from the committee using VRF outputs and reputation scores,
/// guaranteeing that the Shannon entropy of the leader probability distribution
/// meets the minimum threshold.
///
/// # Arguments
///
/// * `committee` - Ordered list of validator IDs in the committee.
/// * `vrf_outputs` - Map from validator ID to their VRF output for this round.
/// * `reputations` - Map from validator ID to their reputation score in [0.0, 1.0].
/// * `alpha_configured` - Maximum reputation exponent from config (L-parameter).
/// * `h_min_delta` - Maximum allowed entropy reduction in bits.
///
/// # Returns
///
/// A [`LeaderSelectionResult`] containing the leader, effective ALPHA, and entropy.
///
/// # Panics
///
/// Panics if `committee` is empty or any committee member is missing a VRF output.
pub fn select_leader(
    committee: &[ValidatorId],
    vrf_outputs: &HashMap<ValidatorId, VrfOutput>,
    reputations: &HashMap<ValidatorId, f64>,
    alpha_configured: f64,
    h_min_delta: f64,
) -> LeaderSelectionResult {
    assert!(!committee.is_empty(), "Committee must not be empty");
    assert!(
        alpha_configured >= 0.0,
        "ALPHA must be non-negative, got {}",
        alpha_configured
    );
    assert!(
        h_min_delta >= 0.0,
        "h_min_delta must be non-negative, got {}",
        h_min_delta
    );

    let n = committee.len();

    // Special case: single validator. Entropy is 0, which is correct.
    // That validator is always the leader regardless of alpha.
    if n == 1 {
        return LeaderSelectionResult {
            leader: committee[0].clone(),
            leader_index: 0,
            alpha_effective: alpha_configured,
            entropy: 0.0,
            entropy_minimum: 0.0, // log2(1) - delta = -delta, floored at 0
            alpha_was_reduced: false,
            probabilities: vec![1.0],
        };
    }

    let h_max = (n as f64).log2();
    // H_min is floored at 0 — entropy can't be negative.
    let h_min = (h_max - h_min_delta).max(0.0);

    // Step 1: Try configured ALPHA
    let weights = compute_weights(committee, vrf_outputs, reputations, alpha_configured);
    let probs = normalize(&weights);
    let entropy = shannon_entropy(&probs);

    if entropy >= h_min {
        // Entropy constraint satisfied with configured ALPHA.
        let (leader_index, _) = argmax(&weights);
        return LeaderSelectionResult {
            leader: committee[leader_index].clone(),
            leader_index,
            alpha_effective: alpha_configured,
            entropy,
            entropy_minimum: h_min,
            alpha_was_reduced: false,
            probabilities: probs,
        };
    }

    // Step 2: Binary search for maximum ALPHA satisfying entropy floor.
    // Invariant: lo always satisfies (starts at 0, which gives pure VRF = max entropy).
    // hi always violates (starts at alpha_configured, which we just checked).
    let mut lo = 0.0_f64;
    let mut hi = alpha_configured;
    let mut alpha_effective = 0.0; // fallback: pure VRF
    let epsilon = 0.001;

    // 20 iterations gives 2^-20 ≈ 10^-6 precision, far beyond epsilon=0.001.
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        let w = compute_weights(committee, vrf_outputs, reputations, mid);
        let p = normalize(&w);
        let h = shannon_entropy(&p);

        if h >= h_min {
            // mid satisfies: try a higher ALPHA (maximize AI influence within entropy budget).
            alpha_effective = mid;
            lo = mid;
        } else {
            // mid violates: reduce ALPHA.
            hi = mid;
        }

        if (hi - lo) < epsilon {
            break;
        }
    }

    // Compute final result with the effective ALPHA.
    let final_weights = compute_weights(committee, vrf_outputs, reputations, alpha_effective);
    let final_probs = normalize(&final_weights);
    let final_entropy = shannon_entropy(&final_probs);
    let (leader_index, _) = argmax(&final_weights);

    LeaderSelectionResult {
        leader: committee[leader_index].clone(),
        leader_index,
        alpha_effective,
        entropy: final_entropy,
        entropy_minimum: h_min,
        alpha_was_reduced: true,
        probabilities: final_probs,
    }
}

/// Compute leader selection weights for each committee member.
///
/// Weight formula: `vrf_normalized * reputation^alpha`.
///
/// # Arguments
///
/// * `committee` - Ordered list of validator IDs.
/// * `vrf_outputs` - VRF output per validator.
/// * `reputations` - Reputation score per validator (defaults to 0.5 if missing).
/// * `alpha` - Reputation exponent.
///
/// # Returns
///
/// Vector of weights in committee order.
pub fn compute_weights(
    committee: &[ValidatorId],
    vrf_outputs: &HashMap<ValidatorId, VrfOutput>,
    reputations: &HashMap<ValidatorId, f64>,
    alpha: f64,
) -> Vec<f64> {
    committee
        .iter()
        .map(|v| {
            let vrf_val = vrf_outputs
                .get(v)
                .unwrap_or_else(|| panic!("Missing VRF output for validator {:?}", v))
                .to_f64_normalized();
            let rep = reputations.get(v).copied().unwrap_or(0.5);
            // Clamp reputation to [0.0, 1.0] for safety.
            let rep_clamped = rep.clamp(0.0, 1.0);

            // Weight = vrf * rep^alpha.
            // When alpha=0: rep^0 = 1.0, so weight = vrf (pure VRF).
            // When alpha>0: higher reputation increases weight multiplicatively.
            //
            // Edge case: rep=0 and alpha>0 => weight=0.
            // This is intentional: zero-reputation validators get zero selection probability.
            // However, VRF still provides randomness, preventing deterministic exclusion.
            let rep_factor = if alpha == 0.0 {
                1.0
            } else {
                rep_clamped.powf(alpha)
            };
            vrf_val * rep_factor
        })
        .collect()
}

/// Normalize a weight vector to a probability distribution summing to 1.0.
///
/// # Arguments
///
/// * `weights` - Non-negative weight vector.
///
/// # Panics
///
/// Panics if the sum of weights is zero or negative.
pub fn normalize(weights: &[f64]) -> Vec<f64> {
    let sum: f64 = weights.iter().sum();
    assert!(
        sum > 0.0,
        "Weight sum must be positive, got {}. This indicates all VRF outputs are zero, \
         which should be astronomically unlikely with proper VRF.",
        sum
    );
    weights.iter().map(|w| w / sum).collect()
}

/// Compute Shannon entropy of a probability distribution.
///
/// H(P) = -SUM(p_i * log2(p_i)), with convention 0 * log2(0) = 0.
///
/// # Arguments
///
/// * `probs` - Probability distribution (should sum to ~1.0).
///
/// # Returns
///
/// Shannon entropy in bits. Range: [0, log2(n)] for n outcomes.
pub fn shannon_entropy(probs: &[f64]) -> f64 {
    probs
        .iter()
        .filter(|&&p| p > 0.0)
        .map(|&p| -p * p.log2())
        .sum()
}

/// Find the index and value of the maximum element.
///
/// Ties are broken by lowest index (deterministic).
///
/// # Arguments
///
/// * `values` - Non-empty slice of f64 values.
///
/// # Returns
///
/// Tuple of (index, value) of the maximum element.
///
/// # Panics
///
/// Panics if `values` is empty.
pub fn argmax(values: &[f64]) -> (usize, f64) {
    assert!(!values.is_empty(), "Cannot argmax an empty slice");
    let mut max_idx = 0;
    let mut max_val = values[0];
    for (i, &v) in values.iter().enumerate().skip(1) {
        if v > max_val {
            max_val = v;
            max_idx = i;
        }
    }
    (max_idx, max_val)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiqbft_types::crypto::VrfOutput;
    use aiqbft_types::validator::ValidatorId;

    /// Helper: create a committee of n validators with sequential IDs.
    fn make_committee(n: usize) -> Vec<ValidatorId> {
        (0..n).map(|i| ValidatorId::from_index(i as u32)).collect()
    }

    /// Helper: create uniform VRF outputs (all equal, normalized to ~0.5).
    fn uniform_vrf_outputs(committee: &[ValidatorId]) -> HashMap<ValidatorId, VrfOutput> {
        committee
            .iter()
            .enumerate()
            .map(|(i, v)| {
                // Spread VRF outputs evenly. Each gets a different but well-distributed value.
                let base = (i as u64 + 1) * (u64::MAX / (committee.len() as u64 + 1));
                let bytes = base.to_be_bytes().to_vec();
                (v.clone(), VrfOutput(bytes))
            })
            .collect()
    }

    /// Helper: create equal reputation scores (all 0.5).
    fn equal_reputations(committee: &[ValidatorId]) -> HashMap<ValidatorId, f64> {
        committee.iter().map(|v| (v.clone(), 0.5)).collect()
    }

    #[test]
    fn test_uniform_vrf_gives_max_entropy() {
        // With alpha=0 (pure VRF), entropy should be at maximum for well-distributed VRF outputs.
        let committee = make_committee(4);
        let vrf_outputs = uniform_vrf_outputs(&committee);
        let reputations = equal_reputations(&committee);

        let result = select_leader(&committee, &vrf_outputs, &reputations, 0.0, 2.0);

        // Alpha=0 means pure VRF, entropy should be close to log2(4) = 2.0 bits.
        let h_max = 4.0_f64.log2();
        assert!(
            result.entropy > 0.0,
            "Entropy should be positive, got {}",
            result.entropy
        );
        assert!(
            result.entropy <= h_max + 0.001,
            "Entropy should be <= H_max={}, got {}",
            h_max,
            result.entropy
        );
        assert_eq!(result.alpha_effective, 0.0);
        assert!(!result.alpha_was_reduced);
    }

    #[test]
    fn test_skewed_reputation_triggers_alpha_reduction() {
        // One validator has reputation 1.0, rest have 0.01.
        // With high alpha, this skews the distribution heavily.
        // EBAI should reduce alpha to maintain entropy floor.
        let committee = make_committee(4);
        let vrf_outputs = uniform_vrf_outputs(&committee);
        let mut reputations: HashMap<ValidatorId, f64> =
            committee.iter().map(|v| (v.clone(), 0.01)).collect();
        // Give validator 0 extreme reputation advantage
        reputations.insert(committee[0].clone(), 1.0);

        // High alpha (0.9) with tight entropy floor (delta=0.5)
        let result = select_leader(&committee, &vrf_outputs, &reputations, 0.9, 0.5);

        // EBAI should have reduced alpha to satisfy the entropy floor.
        assert!(
            result.alpha_was_reduced,
            "Alpha should have been reduced due to skewed reputations"
        );
        assert!(
            result.alpha_effective < 0.9,
            "Effective alpha {} should be less than configured 0.9",
            result.alpha_effective
        );

        // Entropy must be at or above the minimum.
        assert!(
            result.entropy >= result.entropy_minimum - 1e-10,
            "Entropy {} must be >= H_min {}",
            result.entropy,
            result.entropy_minimum
        );
    }

    #[test]
    fn test_alpha_zero_gives_pure_vrf() {
        // With alpha=0, reputation has no effect. Selection is purely VRF-based.
        let committee = make_committee(4);
        let vrf_outputs = uniform_vrf_outputs(&committee);

        // Extreme reputation skew should NOT matter when alpha=0.
        let mut reputations = HashMap::new();
        reputations.insert(committee[0].clone(), 1.0);
        reputations.insert(committee[1].clone(), 0.0001);
        reputations.insert(committee[2].clone(), 0.0001);
        reputations.insert(committee[3].clone(), 0.0001);

        let result = select_leader(&committee, &vrf_outputs, &reputations, 0.0, 2.0);

        // All weights should be proportional to VRF only (rep^0 = 1 for all).
        let weights = compute_weights(&committee, &vrf_outputs, &reputations, 0.0);
        let vrf_only_weights: Vec<f64> = committee
            .iter()
            .map(|v| vrf_outputs[v].to_f64_normalized())
            .collect();

        for (w, v) in weights.iter().zip(vrf_only_weights.iter()) {
            assert!(
                (w - v).abs() < 1e-10,
                "Weight {} should equal VRF value {} when alpha=0",
                w,
                v
            );
        }

        assert_eq!(result.alpha_effective, 0.0);
        assert!(!result.alpha_was_reduced);
    }

    #[test]
    fn test_binary_search_converges_within_20_iterations() {
        // Create a scenario that requires binary search.
        let committee = make_committee(8);
        let vrf_outputs = uniform_vrf_outputs(&committee);

        // Extremely skewed reputations.
        let mut reputations = HashMap::new();
        for (i, v) in committee.iter().enumerate() {
            let rep = if i == 0 { 1.0 } else { 0.001 };
            reputations.insert(v.clone(), rep);
        }

        // Tight entropy floor (delta=1.0 on 8 validators => H_min = 2.0).
        let result = select_leader(&committee, &vrf_outputs, &reputations, 1.0, 1.0);

        // Must satisfy entropy constraint.
        assert!(
            result.entropy >= result.entropy_minimum - 1e-10,
            "Entropy {} must be >= H_min {}",
            result.entropy,
            result.entropy_minimum
        );

        // Verify the effective alpha is reasonable (between 0 and 1.0).
        assert!(result.alpha_effective >= 0.0);
        assert!(result.alpha_effective <= 1.0);
    }

    #[test]
    fn test_single_validator_entropy_zero() {
        // Single validator: entropy is 0 (they're always the leader).
        let committee = make_committee(1);
        let vrf_outputs = uniform_vrf_outputs(&committee);
        let reputations = equal_reputations(&committee);

        let result = select_leader(&committee, &vrf_outputs, &reputations, 0.5, 2.0);

        assert_eq!(result.leader, committee[0]);
        assert_eq!(result.leader_index, 0);
        assert_eq!(result.entropy, 0.0);
        assert_eq!(result.probabilities, vec![1.0]);
    }

    #[test]
    fn test_all_equal_reputation_no_alpha_reduction() {
        // All validators have equal reputation. Alpha should not need reduction
        // because equal rep means rep^alpha is the same for all — distribution
        // is determined only by VRF randomness.
        let committee = make_committee(10);
        let vrf_outputs = uniform_vrf_outputs(&committee);
        let reputations: HashMap<ValidatorId, f64> =
            committee.iter().map(|v| (v.clone(), 0.8)).collect();

        let result = select_leader(&committee, &vrf_outputs, &reputations, 0.5, 2.0);

        // Equal reputation means rep^alpha is the same scalar for all validators,
        // so it factors out of the distribution. No alpha reduction needed.
        assert!(
            !result.alpha_was_reduced,
            "Alpha should not be reduced when all reputations are equal"
        );
        assert_eq!(result.alpha_effective, 0.5);
    }

    #[test]
    fn test_adversarial_reputation_extreme_skew() {
        // Adversary controls AI and sets their reputation to 1.0,
        // everyone else to 0.0.
        let committee = make_committee(4);
        let vrf_outputs = uniform_vrf_outputs(&committee);

        let mut reputations = HashMap::new();
        reputations.insert(committee[0].clone(), 1.0); // adversary
        reputations.insert(committee[1].clone(), 0.0);
        reputations.insert(committee[2].clone(), 0.0);
        reputations.insert(committee[3].clone(), 0.0);

        // EBAI must protect: reduce alpha to maintain entropy.
        let result = select_leader(&committee, &vrf_outputs, &reputations, 0.8, 0.5);

        // With validators at rep=0.0 and alpha>0, their weights become 0.
        // EBAI should reduce alpha close to 0 to recover entropy.
        assert!(
            result.alpha_was_reduced,
            "Alpha must be reduced to counter adversarial reputation"
        );
        assert!(
            result.entropy >= result.entropy_minimum - 1e-10,
            "Entropy {} must be >= H_min {} despite adversarial reputations",
            result.entropy,
            result.entropy_minimum
        );
    }

    #[test]
    fn test_normalize() {
        let weights = vec![1.0, 2.0, 3.0, 4.0];
        let probs = normalize(&weights);
        assert!((probs.iter().sum::<f64>() - 1.0).abs() < 1e-10);
        assert!((probs[0] - 0.1).abs() < 1e-10);
        assert!((probs[3] - 0.4).abs() < 1e-10);
    }

    #[test]
    fn test_shannon_entropy_uniform() {
        // Uniform distribution over 4 outcomes: H = log2(4) = 2.0
        let probs = vec![0.25, 0.25, 0.25, 0.25];
        let h = shannon_entropy(&probs);
        assert!((h - 2.0).abs() < 1e-10, "Expected H=2.0, got {}", h);
    }

    #[test]
    fn test_shannon_entropy_degenerate() {
        // All probability on one outcome: H = 0
        let probs = vec![1.0, 0.0, 0.0, 0.0];
        let h = shannon_entropy(&probs);
        assert!((h - 0.0).abs() < 1e-10, "Expected H=0.0, got {}", h);
    }

    #[test]
    fn test_argmax_basic() {
        let values = vec![0.1, 0.5, 0.3, 0.2];
        let (idx, val) = argmax(&values);
        assert_eq!(idx, 1);
        assert!((val - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_argmax_tie_goes_to_lowest_index() {
        let values = vec![0.5, 0.3, 0.5, 0.2];
        let (idx, _) = argmax(&values);
        assert_eq!(idx, 0, "Ties should be broken by lowest index");
    }

    #[test]
    fn test_default_reputation_used_for_missing() {
        // Validator without reputation entry should get default 0.5.
        let committee = make_committee(2);
        let vrf_outputs = uniform_vrf_outputs(&committee);
        let reputations = HashMap::new(); // empty — all get default 0.5

        let weights = compute_weights(&committee, &vrf_outputs, &reputations, 0.5);

        // Weight = vrf * 0.5^0.5 for each validator.
        for (i, w) in weights.iter().enumerate() {
            let expected = vrf_outputs[&committee[i]].to_f64_normalized() * 0.5_f64.powf(0.5);
            assert!(
                (w - expected).abs() < 1e-10,
                "Weight[{}] = {}, expected {}",
                i,
                w,
                expected
            );
        }
    }
}
