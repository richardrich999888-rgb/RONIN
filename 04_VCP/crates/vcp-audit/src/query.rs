//! Audit query types.

use crate::compliance::ComplianceFramework;
use vcp_types::identifiers::AgentId;

/// Query for filtering audit records.
#[derive(Debug, Clone, Default)]
pub struct AuditQuery {
    /// Filter by agent ID.
    pub agent_id: Option<AgentId>,
    /// Filter by time range (start, end) in nanoseconds.
    pub time_range: Option<(u64, u64)>,
    /// Filter by compliance framework.
    pub framework: Option<ComplianceFramework>,
    /// Filter by pass/fail status.
    pub passed: Option<bool>,
    /// Maximum number of results.
    pub limit: Option<usize>,
}

impl AuditQuery {
    /// Create a new empty query (matches everything).
    pub fn new() -> Self {
        Self::default()
    }

    /// Filter by agent ID.
    pub fn with_agent_id(mut self, agent_id: AgentId) -> Self {
        self.agent_id = Some(agent_id);
        self
    }

    /// Filter by time range.
    pub fn with_time_range(mut self, start_ns: u64, end_ns: u64) -> Self {
        self.time_range = Some((start_ns, end_ns));
        self
    }

    /// Filter by compliance framework.
    pub fn with_framework(mut self, framework: ComplianceFramework) -> Self {
        self.framework = Some(framework);
        self
    }

    /// Filter by pass/fail.
    pub fn with_passed(mut self, passed: bool) -> Self {
        self.passed = Some(passed);
        self
    }

    /// Set result limit.
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_query_matches_all() {
        let q = AuditQuery::new();
        assert!(q.agent_id.is_none());
        assert!(q.time_range.is_none());
        assert!(q.framework.is_none());
        assert!(q.passed.is_none());
        assert!(q.limit.is_none());
    }

    #[test]
    fn builder_pattern() {
        let agent = AgentId::new([1u8; 32]).expect("non-zero");
        let q = AuditQuery::new()
            .with_agent_id(agent)
            .with_time_range(100, 200)
            .with_framework(ComplianceFramework::HIPAA)
            .with_passed(true)
            .with_limit(10);
        assert!(q.agent_id.is_some());
        assert_eq!(q.time_range, Some((100, 200)));
        assert_eq!(q.framework, Some(ComplianceFramework::HIPAA));
        assert_eq!(q.passed, Some(true));
        assert_eq!(q.limit, Some(10));
    }
}
