//! End-to-end DVP verification.
//!
//! Evaluates a DVP result against the original challenge thresholds
//! to determine whether the re-execution outputs are statistically
//! consistent with the original model.

use vcp_types::errors::VCPError;

use crate::challenge::{DVPChallenge, DVPResult};
use crate::statistics::{mean_pairwise_kl, spearman_rank_correlation};

/// Result of DVP verification.
#[derive(Debug, Clone)]
pub struct DVPVerification {
    /// Whether KL divergence is within threshold.
    pub kl_within_threshold: bool,
    /// Whether rank correlation meets minimum.
    pub rank_correlation_sufficient: bool,
    /// Whether canonical deviation is within maximum.
    pub deviation_within_maximum: bool,
    /// Whether p-value exceeds significance level.
    pub statistically_significant: bool,
    /// Overall consistency verdict.
    pub consistent: bool,
}

/// Verifies a DVP result against its challenge thresholds.
///
/// Consistency requires ALL of the following:
/// 1. `mean_kl_divergence <= max_kl_divergence`
/// 2. `rank_correlation >= min_rank_correlation`
/// 3. `max_canonical_deviation <= max_canonical_deviation`
/// 4. `p_value > significance_level`
///
/// # Arguments
///
/// * `challenge` — The original DVP challenge.
/// * `result` — The DVP result from the agent.
///
/// # Errors
///
/// - `VCPError::CognoPrintChallengeIdMismatch` if challenge IDs don't match.
/// - `VCPError::InsufficientSamples` if fewer executions than required.
pub fn verify_dvp(
    challenge: &DVPChallenge,
    result: &DVPResult,
) -> Result<DVPVerification, VCPError> {
    // Verify challenge ID match.
    if challenge.challenge_id() != result.challenge_id() {
        return Err(VCPError::CognoPrintChallengeIdMismatch);
    }

    // Verify sufficient executions.
    if (result.executions().len() as u32) < challenge.repeat_count() {
        return Err(VCPError::InsufficientSamples {
            operation: "dvp_verification",
            required: challenge.repeat_count() as usize,
            actual: result.executions().len(),
        });
    }

    let kl_within_threshold = result.mean_kl_divergence() <= challenge.max_kl_divergence();
    let rank_correlation_sufficient = result.rank_correlation() >= challenge.min_rank_correlation();
    let deviation_within_maximum =
        result.max_canonical_deviation() <= challenge.max_canonical_deviation();
    let statistically_significant = result.p_value() > challenge.significance_level();

    let consistent = kl_within_threshold
        && rank_correlation_sufficient
        && deviation_within_maximum
        && statistically_significant;

    Ok(DVPVerification {
        kl_within_threshold,
        rank_correlation_sufficient,
        deviation_within_maximum,
        statistically_significant,
        consistent,
    })
}

/// Performs statistical analysis on DVP execution outputs.
///
/// Given multiple execution output distributions, computes:
/// - Mean pairwise KL divergence
/// - Mean pairwise Spearman rank correlation
///
/// # Arguments
///
/// * `distributions` — Output distributions from each execution.
///
/// # Returns
///
/// `(mean_kl, mean_spearman)` tuple.
pub fn analyze_executions(
    distributions: &[Vec<f64>],
) -> Result<(f64, f64), VCPError> {
    let n = distributions.len();
    if n < 2 {
        return Err(VCPError::InsufficientSamples {
            operation: "analyze_executions",
            required: 2,
            actual: n,
        });
    }

    let mean_kl = mean_pairwise_kl(distributions)?;

    // Compute mean pairwise Spearman.
    let mut total_rho = 0.0;
    let mut count = 0u64;
    for i in 0..n {
        for j in (i + 1)..n {
            total_rho += spearman_rank_correlation(&distributions[i], &distributions[j])?;
            count += 1;
        }
    }
    let mean_rho = total_rho / count as f64;

    Ok((mean_kl, mean_rho))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::challenge::{DVPChallenge, DVPExecution, DVPResult};
    use vcp_types::identifiers::{AgentId, ExecutionId};

    fn make_agent() -> AgentId {
        AgentId::new([1u8; 32]).unwrap()
    }

    fn make_exec_id() -> ExecutionId {
        ExecutionId::new([2u8; 32]).unwrap()
    }

    fn make_challenge() -> DVPChallenge {
        DVPChallenge::new(
            [0xAA; 32],
            make_agent(),
            make_exec_id(),
            5,
            true,
            0.1,    // max_kl
            0.90,   // min_rank_correlation
            100,    // max_canonical_deviation
            0.01,   // significance_level
        )
        .unwrap()
    }

    fn make_consistent_result() -> DVPResult {
        let executions: Vec<DVPExecution> = (0..5)
            .map(|i| DVPExecution::new(i, vec![0.7, 0.2, 0.1], [i as u8; 32]).unwrap())
            .collect();
        DVPResult::new(
            [0xAA; 32],
            executions,
            0.02,  // kl within 0.1
            0.95,  // rank above 0.90
            50,    // deviation within 100
            0.5,   // p-value above 0.01
            true,
        )
    }

    #[test]
    fn verify_consistent_result() {
        let challenge = make_challenge();
        let result = make_consistent_result();
        let v = verify_dvp(&challenge, &result).unwrap();
        assert!(v.kl_within_threshold);
        assert!(v.rank_correlation_sufficient);
        assert!(v.deviation_within_maximum);
        assert!(v.statistically_significant);
        assert!(v.consistent);
    }

    #[test]
    fn verify_kl_exceeded() {
        let challenge = make_challenge();
        let result = DVPResult::new(
            [0xAA; 32],
            (0..5).map(|i| DVPExecution::new(i, vec![0.5, 0.5], [0; 32]).unwrap()).collect(),
            0.2, // exceeds max_kl of 0.1
            0.95, 50, 0.5, false,
        );
        let v = verify_dvp(&challenge, &result).unwrap();
        assert!(!v.kl_within_threshold);
        assert!(!v.consistent);
    }

    #[test]
    fn verify_rank_below_threshold() {
        let challenge = make_challenge();
        let result = DVPResult::new(
            [0xAA; 32],
            (0..5).map(|i| DVPExecution::new(i, vec![0.5, 0.5], [0; 32]).unwrap()).collect(),
            0.05,
            0.80, // below min_rank of 0.90
            50, 0.5, false,
        );
        let v = verify_dvp(&challenge, &result).unwrap();
        assert!(!v.rank_correlation_sufficient);
        assert!(!v.consistent);
    }

    #[test]
    fn verify_deviation_exceeded() {
        let challenge = make_challenge();
        let result = DVPResult::new(
            [0xAA; 32],
            (0..5).map(|i| DVPExecution::new(i, vec![0.5, 0.5], [0; 32]).unwrap()).collect(),
            0.05, 0.95,
            200, // exceeds max of 100
            0.5, false,
        );
        let v = verify_dvp(&challenge, &result).unwrap();
        assert!(!v.deviation_within_maximum);
        assert!(!v.consistent);
    }

    #[test]
    fn verify_p_value_too_low() {
        let challenge = make_challenge();
        let result = DVPResult::new(
            [0xAA; 32],
            (0..5).map(|i| DVPExecution::new(i, vec![0.5, 0.5], [0; 32]).unwrap()).collect(),
            0.05, 0.95, 50,
            0.005, // below significance of 0.01
            false,
        );
        let v = verify_dvp(&challenge, &result).unwrap();
        assert!(!v.statistically_significant);
        assert!(!v.consistent);
    }

    #[test]
    fn verify_challenge_id_mismatch() {
        let challenge = make_challenge();
        let result = DVPResult::new(
            [0xBB; 32], // Different challenge ID
            (0..5).map(|i| DVPExecution::new(i, vec![0.5, 0.5], [0; 32]).unwrap()).collect(),
            0.05, 0.95, 50, 0.5, true,
        );
        assert!(verify_dvp(&challenge, &result).is_err());
    }

    #[test]
    fn verify_insufficient_executions() {
        let challenge = make_challenge();
        let result = DVPResult::new(
            [0xAA; 32],
            (0..3).map(|i| DVPExecution::new(i, vec![0.5, 0.5], [0; 32]).unwrap()).collect(),
            0.05, 0.95, 50, 0.5, true,
        );
        assert!(verify_dvp(&challenge, &result).is_err());
    }

    #[test]
    fn analyze_identical_distributions() {
        let dists = vec![
            vec![0.5, 0.3, 0.2],
            vec![0.5, 0.3, 0.2],
            vec![0.5, 0.3, 0.2],
        ];
        let (kl, rho) = analyze_executions(&dists).unwrap();
        assert!(kl.abs() < 1e-10, "KL of identical should be ~0, got {kl}");
        assert!((rho - 1.0).abs() < 1e-10, "Spearman of identical should be ~1, got {rho}");
    }

    #[test]
    fn analyze_similar_distributions() {
        let dists = vec![
            vec![0.50, 0.30, 0.20],
            vec![0.51, 0.29, 0.20],
            vec![0.49, 0.31, 0.20],
        ];
        let (kl, rho) = analyze_executions(&dists).unwrap();
        assert!(kl < 0.01, "Similar distributions should have small KL");
        assert!(rho > 0.5, "Similar distributions should have high rank correlation");
    }

    #[test]
    fn analyze_insufficient_distributions() {
        assert!(analyze_executions(&[vec![0.5, 0.5]]).is_err());
    }
}
