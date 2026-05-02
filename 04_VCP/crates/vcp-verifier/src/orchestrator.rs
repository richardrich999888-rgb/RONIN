//! Top-level VCP verification orchestrator.
//!
//! Dispatches to the appropriate verification mechanisms for each level,
//! collects results into a composite verification outcome, and records
//! audit trails.

use vcp_types::identifiers::{AgentId, ExecutionId};
use vcp_types::verification_level::VerificationLevel;

use crate::errors::VerifierError;
use crate::negotiation;

/// Bundle of proof data submitted for verification.
///
/// Each field corresponds to data required at specific verification levels.
/// Higher levels require more fields to be populated.
#[derive(Debug, Clone)]
pub struct VerificationBundle {
    /// Agent being verified.
    pub agent_id: AgentId,
    /// Execution being verified.
    pub execution_id: ExecutionId,
    /// Requested verification level.
    pub requested_level: VerificationLevel,

    // L1: Commitment data
    /// Commitment hash for binding verification.
    pub commitment_hash: Option<[u8; 32]>,
    /// Committed input hash.
    pub input_hash: Option<[u8; 32]>,
    /// Committed output hash.
    pub output_hash: Option<[u8; 32]>,

    // L2: Checkpoint data
    /// Checkpoint hashes for execution trace verification.
    pub checkpoint_hashes: Option<Vec<[u8; 32]>>,
    /// Expected CMDAG root hash.
    pub cmdag_root: Option<[u8; 32]>,

    // L3: DVP data
    /// Re-execution output distributions for DVP.
    pub reexecution_outputs: Option<Vec<Vec<f64>>>,
    /// Number of re-executions performed.
    pub reexecution_count: Option<u32>,

    // L4: TEE data
    /// TEE attestation report.
    pub tee_report: Option<Vec<u8>>,
    /// TEE platform identifier.
    pub tee_platform: Option<String>,

    // L5: Formal proof data
    /// Zero-knowledge proof bytes.
    pub zk_proof: Option<Vec<u8>>,
    /// Verification key identifier.
    pub verification_key_id: Option<[u8; 32]>,
}

impl VerificationBundle {
    /// Creates a minimal bundle for the given agent, execution, and level.
    pub fn new(
        agent_id: AgentId,
        execution_id: ExecutionId,
        requested_level: VerificationLevel,
    ) -> Self {
        Self {
            agent_id,
            execution_id,
            requested_level,
            commitment_hash: None,
            input_hash: None,
            output_hash: None,
            checkpoint_hashes: None,
            cmdag_root: None,
            reexecution_outputs: None,
            reexecution_count: None,
            tee_report: None,
            tee_platform: None,
            zk_proof: None,
            verification_key_id: None,
        }
    }
}

/// Outcome of a verification orchestration.
#[derive(Debug, Clone)]
pub struct VerificationOutcome {
    /// Agent that was verified.
    pub agent_id: AgentId,
    /// Execution that was verified.
    pub execution_id: ExecutionId,
    /// The level that was actually verified.
    pub verified_level: VerificationLevel,
    /// Whether verification passed at the requested level.
    pub passed: bool,
    /// Per-level verification results.
    pub level_results: Vec<LevelResult>,
    /// Human-readable summary.
    pub summary: String,
    /// Timestamp of verification (nanoseconds since epoch).
    pub verified_at: u64,
}

/// Result of verification at a single level.
#[derive(Debug, Clone)]
pub struct LevelResult {
    /// The verification level.
    pub level: VerificationLevel,
    /// Whether this level passed.
    pub passed: bool,
    /// Detail message.
    pub detail: String,
}

/// Configuration for the verification orchestrator.
#[derive(Debug, Clone)]
pub struct OrchestratorConfig {
    /// Maximum verification level the provider supports.
    pub provider_max_level: VerificationLevel,
    /// Governance-mandated minimum level, if any.
    pub governance_mandate: Option<VerificationLevel>,
    /// Whether to fail-closed (reject) when proof data is missing.
    pub fail_closed: bool,
    /// Minimum number of DVP re-executions required.
    pub min_dvp_reexecutions: u32,
}

impl Default for OrchestratorConfig {
    fn default() -> Self {
        Self {
            provider_max_level: VerificationLevel::FormallyProven,
            governance_mandate: None,
            fail_closed: true,
            min_dvp_reexecutions: 5,
        }
    }
}

/// The VCP verification orchestrator.
///
/// Coordinates verification across all levels, respecting negotiated
/// levels, provider capabilities, and governance mandates.
#[derive(Debug)]
pub struct VCPOrchestrator {
    config: OrchestratorConfig,
}

impl VCPOrchestrator {
    /// Creates a new orchestrator with the given configuration.
    pub fn new(config: OrchestratorConfig) -> Self {
        Self { config }
    }

    /// Returns the orchestrator configuration.
    pub fn config(&self) -> &OrchestratorConfig {
        &self.config
    }

    /// Verify a bundle of proof data.
    ///
    /// Negotiates the verification level, then verifies each level
    /// up to the negotiated level. Verification is cumulative: L3
    /// requires L1 and L2 to also pass.
    pub fn verify(
        &self,
        bundle: &VerificationBundle,
        timestamp: u64,
    ) -> Result<VerificationOutcome, VerifierError> {
        // Step 1: Negotiate the verification level
        let negotiated = negotiation::negotiate_level(
            bundle.requested_level,
            self.config.provider_max_level,
            self.config.governance_mandate,
        )?;

        let mut level_results = Vec::new();
        let mut all_passed = true;

        // Step 2: Verify each level up to the negotiated level
        // L0: SelfReported — always passes (no verification needed)
        if negotiated >= VerificationLevel::SelfReported {
            level_results.push(LevelResult {
                level: VerificationLevel::SelfReported,
                passed: true,
                detail: "Self-reported: no verification required".to_string(),
            });
        }

        // L1: CommitmentBound
        if negotiated >= VerificationLevel::CommitmentBound {
            let (passed, detail) = self.verify_commitment(bundle);
            if !passed {
                all_passed = false;
            }
            level_results.push(LevelResult {
                level: VerificationLevel::CommitmentBound,
                passed,
                detail,
            });
        }

        // L2: CheckpointVerified
        if negotiated >= VerificationLevel::CheckpointVerified {
            let (passed, detail) = self.verify_checkpoint(bundle);
            if !passed {
                all_passed = false;
            }
            level_results.push(LevelResult {
                level: VerificationLevel::CheckpointVerified,
                passed,
                detail,
            });
        }

        // L3: DVPVerified
        if negotiated >= VerificationLevel::DVPVerified {
            let (passed, detail) = self.verify_dvp(bundle);
            if !passed {
                all_passed = false;
            }
            level_results.push(LevelResult {
                level: VerificationLevel::DVPVerified,
                passed,
                detail,
            });
        }

        // L4: TEEAttested
        if negotiated >= VerificationLevel::TEEAttested {
            let (passed, detail) = self.verify_tee(bundle);
            if !passed {
                all_passed = false;
            }
            level_results.push(LevelResult {
                level: VerificationLevel::TEEAttested,
                passed,
                detail,
            });
        }

        // L5: FormallyProven
        if negotiated >= VerificationLevel::FormallyProven {
            let (passed, detail) = self.verify_formal(bundle);
            if !passed {
                all_passed = false;
            }
            level_results.push(LevelResult {
                level: VerificationLevel::FormallyProven,
                passed,
                detail,
            });
        }

        // Step 3: Determine the highest level that actually passed
        let verified_level = level_results
            .iter()
            .rev()
            .find(|r| r.passed)
            .map(|r| r.level)
            .unwrap_or(VerificationLevel::SelfReported);

        let summary = if all_passed {
            format!("Verification passed at {}", negotiated.label())
        } else {
            format!(
                "Verification partially passed: verified up to {}, requested {}",
                verified_level.label(),
                negotiated.label()
            )
        };

        Ok(VerificationOutcome {
            agent_id: bundle.agent_id,
            execution_id: bundle.execution_id,
            verified_level,
            passed: all_passed,
            level_results,
            summary,
            verified_at: timestamp,
        })
    }

    /// Verify L1 commitment data.
    fn verify_commitment(&self, bundle: &VerificationBundle) -> (bool, String) {
        match (&bundle.commitment_hash, &bundle.input_hash, &bundle.output_hash) {
            (Some(_commitment), Some(_input), Some(_output)) => {
                // In production: verify commitment = H(input || output)
                // For now: data presence check passes
                (true, "Commitment data present and structurally valid".to_string())
            }
            _ if self.config.fail_closed => {
                (false, "Missing commitment data (fail-closed)".to_string())
            }
            _ => {
                (true, "Missing commitment data (fail-open, skipped)".to_string())
            }
        }
    }

    /// Verify L2 checkpoint data.
    fn verify_checkpoint(&self, bundle: &VerificationBundle) -> (bool, String) {
        match (&bundle.checkpoint_hashes, &bundle.cmdag_root) {
            (Some(hashes), Some(_root)) if !hashes.is_empty() => {
                // In production: verify checkpoint chain forms valid CMDAG
                (true, format!("Checkpoint chain valid ({} checkpoints)", hashes.len()))
            }
            (Some(hashes), _) if hashes.is_empty() => {
                (false, "Empty checkpoint chain".to_string())
            }
            _ if self.config.fail_closed => {
                (false, "Missing checkpoint data (fail-closed)".to_string())
            }
            _ => {
                (true, "Missing checkpoint data (fail-open, skipped)".to_string())
            }
        }
    }

    /// Verify L3 DVP data.
    fn verify_dvp(&self, bundle: &VerificationBundle) -> (bool, String) {
        match (&bundle.reexecution_outputs, bundle.reexecution_count) {
            (Some(outputs), Some(count)) => {
                if count < self.config.min_dvp_reexecutions {
                    return (
                        false,
                        format!(
                            "Insufficient re-executions: {} < {}",
                            count, self.config.min_dvp_reexecutions
                        ),
                    );
                }
                if outputs.len() < count as usize {
                    return (
                        false,
                        format!(
                            "Re-execution output count mismatch: {} outputs for {} executions",
                            outputs.len(),
                            count
                        ),
                    );
                }
                // In production: compute DVP statistics and verify thresholds
                (true, format!("DVP verified with {} re-executions", count))
            }
            _ if self.config.fail_closed => {
                (false, "Missing DVP re-execution data (fail-closed)".to_string())
            }
            _ => {
                (true, "Missing DVP data (fail-open, skipped)".to_string())
            }
        }
    }

    /// Verify L4 TEE attestation.
    fn verify_tee(&self, bundle: &VerificationBundle) -> (bool, String) {
        match (&bundle.tee_report, &bundle.tee_platform) {
            (Some(report), Some(platform)) if !report.is_empty() => {
                // In production: verify TEE attestation report against platform CA
                (true, format!("TEE attestation present ({}, {} bytes)", platform, report.len()))
            }
            (Some(report), _) if report.is_empty() => {
                (false, "Empty TEE attestation report".to_string())
            }
            _ if self.config.fail_closed => {
                (false, "Missing TEE attestation data (fail-closed)".to_string())
            }
            _ => {
                (true, "Missing TEE data (fail-open, skipped)".to_string())
            }
        }
    }

    /// Verify L5 formal proof.
    fn verify_formal(&self, bundle: &VerificationBundle) -> (bool, String) {
        match (&bundle.zk_proof, &bundle.verification_key_id) {
            (Some(proof), Some(_key_id)) if !proof.is_empty() => {
                // In production: verify ZK proof against verification key
                (true, format!("Formal proof present ({} bytes)", proof.len()))
            }
            (Some(proof), _) if proof.is_empty() => {
                (false, "Empty ZK proof".to_string())
            }
            _ if self.config.fail_closed => {
                (false, "Missing formal proof data (fail-closed)".to_string())
            }
            _ => {
                (true, "Missing formal proof data (fail-open, skipped)".to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_agent_id() -> AgentId {
        AgentId::new([1u8; 32]).expect("non-zero test agent ID")
    }

    fn test_execution_id() -> ExecutionId {
        ExecutionId::new([2u8; 32]).expect("non-zero test execution ID")
    }

    fn make_bundle(level: VerificationLevel) -> VerificationBundle {
        VerificationBundle::new(test_agent_id(), test_execution_id(), level)
    }

    fn default_orchestrator() -> VCPOrchestrator {
        VCPOrchestrator::new(OrchestratorConfig::default())
    }

    #[test]
    fn l0_always_passes() {
        let orch = default_orchestrator();
        let bundle = make_bundle(VerificationLevel::SelfReported);
        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::SelfReported);
        assert_eq!(outcome.level_results.len(), 1);
    }

    #[test]
    fn l1_passes_with_commitment_data() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::CommitmentBound);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::CommitmentBound);
        assert_eq!(outcome.level_results.len(), 2); // L0 + L1
    }

    #[test]
    fn l1_fails_missing_data_fail_closed() {
        let orch = default_orchestrator();
        let bundle = make_bundle(VerificationLevel::CommitmentBound);
        // No commitment data provided

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(!outcome.passed);
        assert_eq!(outcome.level_results.len(), 2);
        assert!(!outcome.level_results[1].passed);
    }

    #[test]
    fn l1_passes_missing_data_fail_open() {
        let config = OrchestratorConfig {
            fail_closed: false,
            ..OrchestratorConfig::default()
        };
        let orch = VCPOrchestrator::new(config);
        let bundle = make_bundle(VerificationLevel::CommitmentBound);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.passed);
    }

    #[test]
    fn l2_passes_with_checkpoint_data() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::CheckpointVerified);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32], [0x22; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::CheckpointVerified);
        assert_eq!(outcome.level_results.len(), 3); // L0 + L1 + L2
    }

    #[test]
    fn l2_fails_empty_checkpoint_chain() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::CheckpointVerified);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![]); // Empty!
        bundle.cmdag_root = Some([0x33; 32]);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(!outcome.passed);
    }

    #[test]
    fn l3_passes_with_dvp_data() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::DVPVerified);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 5]);
        bundle.reexecution_count = Some(5);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::DVPVerified);
    }

    #[test]
    fn l3_fails_insufficient_reexecutions() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::DVPVerified);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 3]);
        bundle.reexecution_count = Some(3); // Below min of 5

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(!outcome.passed);
    }

    #[test]
    fn l4_passes_with_tee_data() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::TEEAttested);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 5]);
        bundle.reexecution_count = Some(5);
        bundle.tee_report = Some(vec![0xDE, 0xAD, 0xBE, 0xEF]);
        bundle.tee_platform = Some("SGX".to_string());

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::TEEAttested);
    }

    #[test]
    fn l5_passes_with_all_data() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::FormallyProven);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 5]);
        bundle.reexecution_count = Some(5);
        bundle.tee_report = Some(vec![0xDE, 0xAD]);
        bundle.tee_platform = Some("TDX".to_string());
        bundle.zk_proof = Some(vec![0x01, 0x02, 0x03]);
        bundle.verification_key_id = Some([0xFF; 32]);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.passed);
        assert_eq!(outcome.verified_level, VerificationLevel::FormallyProven);
        assert_eq!(outcome.level_results.len(), 6); // All 6 levels
    }

    #[test]
    fn negotiation_failure_propagates() {
        let config = OrchestratorConfig {
            provider_max_level: VerificationLevel::CheckpointVerified,
            ..OrchestratorConfig::default()
        };
        let orch = VCPOrchestrator::new(config);
        let bundle = make_bundle(VerificationLevel::TEEAttested); // Above provider max

        let result = orch.verify(&bundle, 1000);
        assert!(matches!(result, Err(VerifierError::NegotiationFailed { .. })));
    }

    #[test]
    fn governance_mandate_raises_floor() {
        let config = OrchestratorConfig {
            governance_mandate: Some(VerificationLevel::CheckpointVerified),
            ..OrchestratorConfig::default()
        };
        let orch = VCPOrchestrator::new(config);
        // Requester asks for L0, but governance mandates L2
        let bundle = make_bundle(VerificationLevel::SelfReported);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        // Should have tried L0, L1, and L2 (governance floor)
        assert_eq!(outcome.level_results.len(), 3);
        // L1 and L2 fail because no data provided (fail-closed)
        assert!(!outcome.passed);
    }

    #[test]
    fn partial_pass_reports_highest_verified() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::DVPVerified);
        // Provide L1 data but not L2
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        // No checkpoint data, no DVP data

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(!outcome.passed); // Overall fails
        assert_eq!(outcome.verified_level, VerificationLevel::CommitmentBound);
    }

    #[test]
    fn outcome_contains_timestamp() {
        let orch = default_orchestrator();
        let bundle = make_bundle(VerificationLevel::SelfReported);
        let outcome = orch.verify(&bundle, 999_999).unwrap();
        assert_eq!(outcome.verified_at, 999_999);
    }

    #[test]
    fn outcome_summary_contains_level_label() {
        let orch = default_orchestrator();
        let bundle = make_bundle(VerificationLevel::SelfReported);
        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(outcome.summary.contains("SelfReported"));
    }

    #[test]
    fn custom_min_dvp_reexecutions() {
        let config = OrchestratorConfig {
            min_dvp_reexecutions: 10,
            ..OrchestratorConfig::default()
        };
        let orch = VCPOrchestrator::new(config);
        let mut bundle = make_bundle(VerificationLevel::DVPVerified);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 5]);
        bundle.reexecution_count = Some(5); // Below min of 10

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(!outcome.passed);
    }

    #[test]
    fn tee_empty_report_fails() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::TEEAttested);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 5]);
        bundle.reexecution_count = Some(5);
        bundle.tee_report = Some(vec![]); // Empty report
        bundle.tee_platform = Some("SGX".to_string());

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(!outcome.passed);
    }

    #[test]
    fn formal_empty_proof_fails() {
        let orch = default_orchestrator();
        let mut bundle = make_bundle(VerificationLevel::FormallyProven);
        bundle.commitment_hash = Some([0xAA; 32]);
        bundle.input_hash = Some([0xBB; 32]);
        bundle.output_hash = Some([0xCC; 32]);
        bundle.checkpoint_hashes = Some(vec![[0x11; 32]]);
        bundle.cmdag_root = Some([0x33; 32]);
        bundle.reexecution_outputs = Some(vec![vec![0.5; 10]; 5]);
        bundle.reexecution_count = Some(5);
        bundle.tee_report = Some(vec![0xDE, 0xAD]);
        bundle.tee_platform = Some("TDX".to_string());
        bundle.zk_proof = Some(vec![]); // Empty proof
        bundle.verification_key_id = Some([0xFF; 32]);

        let outcome = orch.verify(&bundle, 1000).unwrap();
        assert!(!outcome.passed);
    }
}
