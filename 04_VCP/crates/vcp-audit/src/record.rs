//! Audit record types.

use crate::compliance::ComplianceFramework;
use sha2::{Digest, Sha256};
use vcp_types::identifiers::{AgentId, ExecutionId};
use vcp_types::verification_level::VerificationLevel;

/// A single audit record documenting a verification event.
#[derive(Debug, Clone)]
pub struct AuditRecord {
    /// Unique record identifier (content-addressed).
    pub record_id: [u8; 32],
    /// Timestamp (Unix epoch nanoseconds).
    pub timestamp_ns: u64,
    /// Agent that was verified.
    pub agent_id: AgentId,
    /// Execution that was verified.
    pub execution_id: ExecutionId,
    /// Verification level achieved.
    pub level_achieved: VerificationLevel,
    /// Whether verification passed.
    pub passed: bool,
    /// Confidence score (0.0–1.0).
    pub confidence: f64,
    /// Human-readable event description.
    pub description: String,
    /// Applicable compliance frameworks.
    pub frameworks: Vec<ComplianceFramework>,
    /// Optional verification details (CBOR-encoded metadata).
    pub metadata: Vec<u8>,
}

impl AuditRecord {
    /// Create a new audit record with a content-addressed ID.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        timestamp_ns: u64,
        agent_id: AgentId,
        execution_id: ExecutionId,
        level_achieved: VerificationLevel,
        passed: bool,
        confidence: f64,
        description: String,
        frameworks: Vec<ComplianceFramework>,
    ) -> Self {
        let record_id = Self::compute_id(timestamp_ns, &agent_id, &execution_id);
        Self {
            record_id,
            timestamp_ns,
            agent_id,
            execution_id,
            level_achieved,
            passed,
            confidence,
            description,
            frameworks,
            metadata: Vec::new(),
        }
    }

    /// Compute content-addressed record ID.
    fn compute_id(
        timestamp_ns: u64,
        agent_id: &AgentId,
        execution_id: &ExecutionId,
    ) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(b"VCP-AUDIT/");
        hasher.update(timestamp_ns.to_le_bytes());
        hasher.update(agent_id.as_bytes());
        hasher.update(execution_id.as_bytes());
        let mut id = [0u8; 32];
        id.copy_from_slice(&hasher.finalize());
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_agent() -> AgentId {
        AgentId::new([1u8; 32]).expect("non-zero test agent ID")
    }

    fn test_execution() -> ExecutionId {
        ExecutionId::new([2u8; 32]).expect("non-zero test execution ID")
    }

    #[test]
    fn record_creation() {
        let record = AuditRecord::new(
            1_000_000,
            test_agent(),
            test_execution(),
            VerificationLevel::DVPVerified,
            true,
            0.95,
            "DVP verification passed".to_string(),
            vec![ComplianceFramework::SOC2],
        );
        assert_ne!(record.record_id, [0u8; 32]);
        assert!(record.passed);
        assert_eq!(record.level_achieved, VerificationLevel::DVPVerified);
        assert_eq!(record.frameworks.len(), 1);
    }

    #[test]
    fn record_id_deterministic() {
        let r1 = AuditRecord::new(
            1000, test_agent(), test_execution(),
            VerificationLevel::SelfReported, true, 0.5,
            "test".to_string(), vec![],
        );
        let r2 = AuditRecord::new(
            1000, test_agent(), test_execution(),
            VerificationLevel::SelfReported, true, 0.5,
            "test".to_string(), vec![],
        );
        assert_eq!(r1.record_id, r2.record_id);
    }

    #[test]
    fn record_id_changes_with_timestamp() {
        let r1 = AuditRecord::new(
            1000, test_agent(), test_execution(),
            VerificationLevel::SelfReported, true, 0.5,
            "test".to_string(), vec![],
        );
        let r2 = AuditRecord::new(
            2000, test_agent(), test_execution(),
            VerificationLevel::SelfReported, true, 0.5,
            "test".to_string(), vec![],
        );
        assert_ne!(r1.record_id, r2.record_id);
    }

    #[test]
    fn record_with_metadata() {
        let mut record = AuditRecord::new(
            1000, test_agent(), test_execution(),
            VerificationLevel::SelfReported, true, 0.5,
            "test".to_string(), vec![],
        );
        record.metadata = vec![0xCA, 0xFE];
        assert_eq!(record.metadata.len(), 2);
    }
}
