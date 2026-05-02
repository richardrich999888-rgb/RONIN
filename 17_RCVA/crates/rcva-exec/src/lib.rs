//! Deterministic execution accountability records (Layer 4 of M-DAL).

use rcva_types::{Commitment, NodeId, VerificationResult};
use sha3::{Digest, Sha3_256};

const TAG_EXEC_RECORD: &[u8] = b"RCVA_EXEC_RECORD_V1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionCode {
    Allow,
    RejectCascadeRevoked,
    RejectLiabilityPolicy,
}

impl DecisionCode {
    fn to_byte(self) -> u8 {
        match self {
            DecisionCode::Allow => 0,
            DecisionCode::RejectCascadeRevoked => 1,
            DecisionCode::RejectLiabilityPolicy => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionInput {
    pub payload_hash: Commitment,
    pub node_id: NodeId,
    pub lineage_root: Commitment,
    pub liability_commitment: Commitment,
    pub liability_score_ppm: u32,
    pub revocation_snapshot_id: [u8; 32],
    pub revocation_commitment: Commitment,
    pub execution_context_hash: Commitment,
    pub policy_version: u32,
    pub max_allowed_liability_ppm: u32,
    pub rcva_result: VerificationResult,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionRecord {
    pub record_id: [u8; 32],
    pub payload_hash: Commitment,
    pub node_id: NodeId,
    pub lineage_root: Commitment,
    pub liability_commitment: Commitment,
    pub liability_score_ppm: u32,
    pub revocation_snapshot_id: [u8; 32],
    pub revocation_commitment: Commitment,
    pub execution_context_hash: Commitment,
    pub policy_version: u32,
    pub max_allowed_liability_ppm: u32,
    pub decision_code: DecisionCode,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    #[error("liability score exceeds fixed-point scale")]
    InvalidLiabilityScore,
    #[error("record integrity mismatch")]
    IntegrityMismatch,
}

pub fn build_record(input: &ExecutionInput) -> Result<ExecutionRecord, ExecError> {
    if input.liability_score_ppm > 1_000_000 || input.max_allowed_liability_ppm > 1_000_000 {
        return Err(ExecError::InvalidLiabilityScore);
    }

    let decision_code = derive_decision(input);
    let record_id = compute_record_id(input, decision_code);

    Ok(ExecutionRecord {
        record_id,
        payload_hash: input.payload_hash,
        node_id: input.node_id,
        lineage_root: input.lineage_root,
        liability_commitment: input.liability_commitment,
        liability_score_ppm: input.liability_score_ppm,
        revocation_snapshot_id: input.revocation_snapshot_id,
        revocation_commitment: input.revocation_commitment,
        execution_context_hash: input.execution_context_hash,
        policy_version: input.policy_version,
        max_allowed_liability_ppm: input.max_allowed_liability_ppm,
        decision_code,
    })
}

pub fn verify_record(record: &ExecutionRecord) -> Result<DecisionCode, ExecError> {
    if record.liability_score_ppm > 1_000_000 || record.max_allowed_liability_ppm > 1_000_000 {
        return Err(ExecError::InvalidLiabilityScore);
    }

    let expected = compute_record_id_from_record(record);
    if expected != record.record_id {
        return Err(ExecError::IntegrityMismatch);
    }

    Ok(record.decision_code)
}

fn derive_decision(input: &ExecutionInput) -> DecisionCode {
    match input.rcva_result {
        VerificationResult::CascadeRevoked { .. } => DecisionCode::RejectCascadeRevoked,
        VerificationResult::Valid => {
            if input.liability_score_ppm > input.max_allowed_liability_ppm {
                DecisionCode::RejectLiabilityPolicy
            } else {
                DecisionCode::Allow
            }
        }
    }
}

fn compute_record_id(input: &ExecutionInput, decision_code: DecisionCode) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(TAG_EXEC_RECORD);
    h.update(input.payload_hash);
    h.update(input.node_id.as_bytes());
    h.update(input.lineage_root);
    h.update(input.liability_commitment);
    h.update(input.liability_score_ppm.to_be_bytes());
    h.update(input.revocation_snapshot_id);
    h.update(input.revocation_commitment);
    h.update(input.execution_context_hash);
    h.update(input.policy_version.to_be_bytes());
    h.update(input.max_allowed_liability_ppm.to_be_bytes());
    h.update([decision_code.to_byte()]);
    h.finalize().into()
}

fn compute_record_id_from_record(record: &ExecutionRecord) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(TAG_EXEC_RECORD);
    h.update(record.payload_hash);
    h.update(record.node_id.as_bytes());
    h.update(record.lineage_root);
    h.update(record.liability_commitment);
    h.update(record.liability_score_ppm.to_be_bytes());
    h.update(record.revocation_snapshot_id);
    h.update(record.revocation_commitment);
    h.update(record.execution_context_hash);
    h.update(record.policy_version.to_be_bytes());
    h.update(record.max_allowed_liability_ppm.to_be_bytes());
    h.update([record.decision_code.to_byte()]);
    h.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(v: u8) -> Commitment {
        [v; 32]
    }

    #[test]
    fn deterministic_record_id() {
        let input = ExecutionInput {
            payload_hash: c(1),
            node_id: NodeId::from_u64(7),
            lineage_root: c(2),
            liability_commitment: c(3),
            liability_score_ppm: 120_000,
            revocation_snapshot_id: c(4),
            revocation_commitment: c(5),
            execution_context_hash: c(6),
            policy_version: 1,
            max_allowed_liability_ppm: 200_000,
            rcva_result: VerificationResult::Valid,
        };

        let a = build_record(&input).unwrap();
        let b = build_record(&input).unwrap();
        assert_eq!(a.record_id, b.record_id);
        assert_eq!(a.decision_code, DecisionCode::Allow);
    }

    #[test]
    fn cascade_revoked_forces_reject() {
        let input = ExecutionInput {
            payload_hash: c(1),
            node_id: NodeId::from_u64(7),
            lineage_root: c(2),
            liability_commitment: c(3),
            liability_score_ppm: 1,
            revocation_snapshot_id: c(4),
            revocation_commitment: c(5),
            execution_context_hash: c(6),
            policy_version: 1,
            max_allowed_liability_ppm: 1_000_000,
            rcva_result: VerificationResult::CascadeRevoked {
                revoked_ancestor: NodeId::from_u64(1),
            },
        };

        let rec = build_record(&input).unwrap();
        assert_eq!(rec.decision_code, DecisionCode::RejectCascadeRevoked);
    }

    #[test]
    fn tamper_detection() {
        let input = ExecutionInput {
            payload_hash: c(1),
            node_id: NodeId::from_u64(7),
            lineage_root: c(2),
            liability_commitment: c(3),
            liability_score_ppm: 120_000,
            revocation_snapshot_id: c(4),
            revocation_commitment: c(5),
            execution_context_hash: c(6),
            policy_version: 1,
            max_allowed_liability_ppm: 10_000,
            rcva_result: VerificationResult::Valid,
        };

        let mut rec = build_record(&input).unwrap();
        rec.liability_score_ppm = 0;
        let err = verify_record(&rec).unwrap_err();
        assert_eq!(err, ExecError::IntegrityMismatch);
    }
}
