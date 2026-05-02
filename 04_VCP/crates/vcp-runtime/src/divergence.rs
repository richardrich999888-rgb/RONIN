//! Step-level divergence detection between two execution traces.
//!
//! Compares two traces step-by-step and reports every point of divergence.

use crate::trace::ExecutionTrace;
use serde::{Serialize, Deserialize};
use vcp_types::errors::VCPError;

/// Type of divergence detected between two traces.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DivergenceType {
    /// Output hashes differ at this step.
    OutputMismatch,
    /// State hashes differ at this step.
    StateMismatch,
    /// Operation names differ at this step.
    OperationMismatch,
    /// Step exists in trace A but not in trace B.
    MissingInB,
    /// Step exists in trace B but not in trace A.
    MissingInA,
    /// Seeds differ between traces.
    SeedMismatch,
}

/// Report of a single divergence point between two traces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DivergenceReport {
    /// Step index where divergence was detected.
    pub step_index: usize,
    /// Expected hash (from trace A).
    pub expected_hash: [u8; 32],
    /// Actual hash (from trace B).
    pub actual_hash: [u8; 32],
    /// Type of divergence.
    pub divergence_type: DivergenceType,
}

/// Detects all divergences between two execution traces.
///
/// Compares step-by-step and reports every point of mismatch.
///
/// # Arguments
///
/// * `trace_a` — The reference (expected) trace.
/// * `trace_b` — The comparison (actual) trace.
///
/// # Returns
///
/// A list of all divergence reports. Empty list means traces are identical.
pub fn detect_divergence(
    trace_a: &ExecutionTrace,
    trace_b: &ExecutionTrace,
) -> Result<Vec<DivergenceReport>, VCPError> {
    let mut reports = Vec::new();

    // Check seed mismatch.
    if trace_a.seed != trace_b.seed {
        reports.push(DivergenceReport {
            step_index: 0,
            expected_hash: trace_a.input_hash,
            actual_hash: trace_b.input_hash,
            divergence_type: DivergenceType::SeedMismatch,
        });
    }

    let min_len = trace_a.steps.len().min(trace_b.steps.len());

    // Compare overlapping steps.
    for i in 0..min_len {
        let a = &trace_a.steps[i];
        let b = &trace_b.steps[i];

        if a.operation != b.operation {
            reports.push(DivergenceReport {
                step_index: i,
                expected_hash: a.output_hash,
                actual_hash: b.output_hash,
                divergence_type: DivergenceType::OperationMismatch,
            });
        }

        if a.output_hash != b.output_hash {
            reports.push(DivergenceReport {
                step_index: i,
                expected_hash: a.output_hash,
                actual_hash: b.output_hash,
                divergence_type: DivergenceType::OutputMismatch,
            });
        }

        if a.state_hash != b.state_hash {
            reports.push(DivergenceReport {
                step_index: i,
                expected_hash: a.state_hash,
                actual_hash: b.state_hash,
                divergence_type: DivergenceType::StateMismatch,
            });
        }
    }

    // Report extra steps in A.
    for i in min_len..trace_a.steps.len() {
        reports.push(DivergenceReport {
            step_index: i,
            expected_hash: trace_a.steps[i].output_hash,
            actual_hash: [0u8; 32],
            divergence_type: DivergenceType::MissingInB,
        });
    }

    // Report extra steps in B.
    for i in min_len..trace_b.steps.len() {
        reports.push(DivergenceReport {
            step_index: i,
            expected_hash: [0u8; 32],
            actual_hash: trace_b.steps[i].output_hash,
            divergence_type: DivergenceType::MissingInA,
        });
    }

    Ok(reports)
}
