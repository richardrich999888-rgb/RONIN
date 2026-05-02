//! DVP challenge and result types.
//!
//! A DVP challenge instructs an agent to re-execute a computation
//! multiple times. The result contains statistical metrics over the
//! repeated executions.
//!
//! ## Token Match Modes (Section 12.2)
//!
//! - **Exact**: Tokens must match exactly.
//! - **TopKMatch**: Top-K tokens must overlap.
//! - **Distribution**: KL divergence below threshold.
//! - **RankOrder**: Spearman rank correlation above threshold.

use vcp_types::errors::VCPError;
use vcp_types::identifiers::{AgentId, ExecutionId};

/// Token match mode for DVP comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenMatchMode {
    /// Tokens must match exactly.
    Exact,
    /// Top-K tokens must overlap.
    TopKMatch,
    /// KL divergence below threshold.
    Distribution,
    /// Spearman rank correlation above threshold.
    RankOrder,
}

impl TokenMatchMode {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Exact => 0x01,
            Self::TopKMatch => 0x02,
            Self::Distribution => 0x03,
            Self::RankOrder => 0x04,
        }
    }

    /// Creates a token match mode from its wire code.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0x01 => Ok(Self::Exact),
            0x02 => Ok(Self::TopKMatch),
            0x03 => Ok(Self::Distribution),
            0x04 => Ok(Self::RankOrder),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "token_match_mode",
                value: format!("0x{code:02X}"),
                min: "0x01".to_string(),
                max: "0x04".to_string(),
            }),
        }
    }

    /// Returns a human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Exact => "Exact",
            Self::TopKMatch => "TopKMatch",
            Self::Distribution => "Distribution",
            Self::RankOrder => "RankOrder",
        }
    }
}

/// A DVP challenge instructing an agent to re-execute.
#[derive(Debug, Clone)]
pub struct DVPChallenge {
    /// Unique challenge identifier.
    challenge_id: [u8; 32],
    /// The agent being challenged.
    agent_id: AgentId,
    /// The execution to re-run.
    execution_id: ExecutionId,
    /// Number of re-executions required (minimum 5).
    repeat_count: u32,
    /// Whether to use the same input for all re-executions.
    same_input: bool,
    /// Maximum allowed KL divergence.
    max_kl_divergence: f64,
    /// Minimum required Spearman rank correlation.
    min_rank_correlation: f64,
    /// Maximum canonical deviation in mantissa units.
    max_canonical_deviation: u64,
    /// Statistical significance level (e.g., 0.01 for 99% confidence).
    significance_level: f64,
}

impl DVPChallenge {
    /// Creates a new DVP challenge.
    ///
    /// # Errors
    ///
    /// - `VCPError::InsufficientSamples` if `repeat_count < 5`.
    /// - `VCPError::InvalidConfigValue` if `significance_level` not in (0, 1).
    /// - `VCPError::InvalidConfigValue` if `max_kl_divergence <= 0`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        challenge_id: [u8; 32],
        agent_id: AgentId,
        execution_id: ExecutionId,
        repeat_count: u32,
        same_input: bool,
        max_kl_divergence: f64,
        min_rank_correlation: f64,
        max_canonical_deviation: u64,
        significance_level: f64,
    ) -> Result<Self, VCPError> {
        if repeat_count < 5 {
            return Err(VCPError::InsufficientSamples {
                operation: "dvp_challenge",
                required: 5,
                actual: repeat_count as usize,
            });
        }
        if significance_level <= 0.0 || significance_level >= 1.0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "significance_level",
                value: significance_level.to_string(),
                min: "0.0 (exclusive)".to_string(),
                max: "1.0 (exclusive)".to_string(),
            });
        }
        if max_kl_divergence <= 0.0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "max_kl_divergence",
                value: max_kl_divergence.to_string(),
                min: "0.0 (exclusive)".to_string(),
                max: "inf".to_string(),
            });
        }

        Ok(Self {
            challenge_id,
            agent_id,
            execution_id,
            repeat_count,
            same_input,
            max_kl_divergence,
            min_rank_correlation,
            max_canonical_deviation,
            significance_level,
        })
    }

    pub fn challenge_id(&self) -> &[u8; 32] { &self.challenge_id }
    pub fn agent_id(&self) -> &AgentId { &self.agent_id }
    pub fn execution_id(&self) -> &ExecutionId { &self.execution_id }
    pub fn repeat_count(&self) -> u32 { self.repeat_count }
    pub fn same_input(&self) -> bool { self.same_input }
    pub fn max_kl_divergence(&self) -> f64 { self.max_kl_divergence }
    pub fn min_rank_correlation(&self) -> f64 { self.min_rank_correlation }
    pub fn max_canonical_deviation(&self) -> u64 { self.max_canonical_deviation }
    pub fn significance_level(&self) -> f64 { self.significance_level }
}

/// A single DVP execution result.
#[derive(Debug, Clone)]
pub struct DVPExecution {
    /// Execution index (0-based).
    index: u32,
    /// Output token distribution (softmax probabilities, top-K).
    output_distribution: Vec<f64>,
    /// Commitment to the full output.
    output_commitment: [u8; 32],
}

impl DVPExecution {
    /// Creates a new DVP execution result.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::EmptyInput` if `output_distribution` is empty.
    pub fn new(
        index: u32,
        output_distribution: Vec<f64>,
        output_commitment: [u8; 32],
    ) -> Result<Self, VCPError> {
        if output_distribution.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "dvp_execution_distribution",
            });
        }
        Ok(Self {
            index,
            output_distribution,
            output_commitment,
        })
    }

    pub fn index(&self) -> u32 { self.index }
    pub fn output_distribution(&self) -> &[f64] { &self.output_distribution }
    pub fn output_commitment(&self) -> &[u8; 32] { &self.output_commitment }
}

/// The result of a DVP challenge.
#[derive(Debug, Clone)]
pub struct DVPResult {
    /// Challenge this result responds to.
    challenge_id: [u8; 32],
    /// Individual execution results.
    executions: Vec<DVPExecution>,
    /// Mean KL divergence across execution pairs.
    mean_kl_divergence: f64,
    /// Spearman rank correlation across executions.
    rank_correlation: f64,
    /// Maximum canonical deviation observed.
    max_canonical_deviation: u64,
    /// Statistical test p-value.
    p_value: f64,
    /// Whether results are statistically consistent.
    consistent: bool,
}

impl DVPResult {
    /// Creates a new DVP result.
    pub fn new(
        challenge_id: [u8; 32],
        executions: Vec<DVPExecution>,
        mean_kl_divergence: f64,
        rank_correlation: f64,
        max_canonical_deviation: u64,
        p_value: f64,
        consistent: bool,
    ) -> Self {
        Self {
            challenge_id,
            executions,
            mean_kl_divergence,
            rank_correlation,
            max_canonical_deviation,
            p_value,
            consistent,
        }
    }

    pub fn challenge_id(&self) -> &[u8; 32] { &self.challenge_id }
    pub fn executions(&self) -> &[DVPExecution] { &self.executions }
    pub fn mean_kl_divergence(&self) -> f64 { self.mean_kl_divergence }
    pub fn rank_correlation(&self) -> f64 { self.rank_correlation }
    pub fn max_canonical_deviation(&self) -> u64 { self.max_canonical_deviation }
    pub fn p_value(&self) -> f64 { self.p_value }
    pub fn consistent(&self) -> bool { self.consistent }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_agent() -> AgentId {
        AgentId::new([1u8; 32]).unwrap()
    }

    fn make_exec_id() -> ExecutionId {
        ExecutionId::new([2u8; 32]).unwrap()
    }

    #[test]
    fn token_match_mode_roundtrip() {
        for code in [0x01, 0x02, 0x03, 0x04] {
            let mode = TokenMatchMode::from_u8(code).unwrap();
            assert_eq!(mode.as_u8(), code);
        }
    }

    #[test]
    fn token_match_mode_rejects_invalid() {
        assert!(TokenMatchMode::from_u8(0x00).is_err());
        assert!(TokenMatchMode::from_u8(0x05).is_err());
    }

    #[test]
    fn token_match_mode_labels() {
        assert_eq!(TokenMatchMode::Exact.label(), "Exact");
        assert_eq!(TokenMatchMode::TopKMatch.label(), "TopKMatch");
        assert_eq!(TokenMatchMode::Distribution.label(), "Distribution");
        assert_eq!(TokenMatchMode::RankOrder.label(), "RankOrder");
    }

    #[test]
    fn challenge_creation_valid() {
        let c = DVPChallenge::new(
            [0xAA; 32], make_agent(), make_exec_id(),
            5, true, 0.1, 0.95, 100, 0.01,
        ).unwrap();
        assert_eq!(c.repeat_count(), 5);
        assert!(c.same_input());
        assert_eq!(c.significance_level(), 0.01);
    }

    #[test]
    fn challenge_rejects_insufficient_repeats() {
        let result = DVPChallenge::new(
            [0; 32], make_agent(), make_exec_id(),
            4, true, 0.1, 0.95, 100, 0.01,
        );
        assert!(result.is_err());
    }

    #[test]
    fn challenge_rejects_invalid_significance() {
        // Zero
        assert!(DVPChallenge::new(
            [0; 32], make_agent(), make_exec_id(),
            5, true, 0.1, 0.95, 100, 0.0,
        ).is_err());
        // One
        assert!(DVPChallenge::new(
            [0; 32], make_agent(), make_exec_id(),
            5, true, 0.1, 0.95, 100, 1.0,
        ).is_err());
    }

    #[test]
    fn challenge_rejects_invalid_kl() {
        assert!(DVPChallenge::new(
            [0; 32], make_agent(), make_exec_id(),
            5, true, 0.0, 0.95, 100, 0.01,
        ).is_err());
    }

    #[test]
    fn dvp_execution_valid() {
        let exec = DVPExecution::new(0, vec![0.7, 0.2, 0.1], [0xBB; 32]).unwrap();
        assert_eq!(exec.index(), 0);
        assert_eq!(exec.output_distribution().len(), 3);
    }

    #[test]
    fn dvp_execution_empty_distribution_rejected() {
        assert!(DVPExecution::new(0, vec![], [0; 32]).is_err());
    }

    #[test]
    fn dvp_result_creation() {
        let result = DVPResult::new(
            [0xCC; 32],
            vec![],
            0.05,
            0.98,
            10,
            0.5,
            true,
        );
        assert!(result.consistent());
        assert_eq!(result.mean_kl_divergence(), 0.05);
        assert_eq!(result.rank_correlation(), 0.98);
    }
}
