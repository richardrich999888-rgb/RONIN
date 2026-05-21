//! Audit storage trait and in-memory implementation.

use crate::errors::AuditError;
use crate::query::AuditQuery;
use crate::record::AuditRecord;
use crate::retention;
use std::collections::HashMap;

/// Trait for audit record storage backends.
///
/// Implementations must enforce retention policies.
pub trait AuditStorage: Send + Sync {
    /// Store an audit record.
    fn store(&mut self, record: AuditRecord) -> Result<(), AuditError>;

    /// Query stored records.
    fn query(&self, query: &AuditQuery) -> Result<Vec<&AuditRecord>, AuditError>;

    /// Delete a record by ID (subject to retention policies).
    fn delete(&mut self, record_id: &[u8; 32], current_year: u32, creation_year: u32) -> Result<(), AuditError>;

    /// Count all stored records.
    fn count(&self) -> usize;
}

/// In-memory audit storage for testing.
pub struct InMemoryAuditStorage {
    records: HashMap<[u8; 32], AuditRecord>,
}

impl InMemoryAuditStorage {
    /// Create a new empty in-memory storage.
    pub fn new() -> Self {
        Self {
            records: HashMap::new(),
        }
    }
}

impl Default for InMemoryAuditStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl AuditStorage for InMemoryAuditStorage {
    fn store(&mut self, record: AuditRecord) -> Result<(), AuditError> {
        if self.records.contains_key(&record.record_id) {
            return Err(AuditError::DuplicateRecordId(record.record_id));
        }
        self.records.insert(record.record_id, record);
        Ok(())
    }

    fn query(&self, query: &AuditQuery) -> Result<Vec<&AuditRecord>, AuditError> {
        let mut results: Vec<&AuditRecord> = self
            .records
            .values()
            .filter(|r| {
                // Agent ID filter
                if let Some(ref agent_id) = query.agent_id {
                    if r.agent_id != *agent_id {
                        return false;
                    }
                }
                // Time range filter
                if let Some((start, end)) = query.time_range {
                    if r.timestamp_ns < start || r.timestamp_ns > end {
                        return false;
                    }
                }
                // Framework filter
                if let Some(framework) = query.framework {
                    if !r.frameworks.contains(&framework) {
                        return false;
                    }
                }
                // Pass/fail filter
                if let Some(passed) = query.passed {
                    if r.passed != passed {
                        return false;
                    }
                }
                true
            })
            .collect();

        // Sort by timestamp (newest first)
        results.sort_by(|a, b| b.timestamp_ns.cmp(&a.timestamp_ns));

        // Apply limit
        if let Some(limit) = query.limit {
            results.truncate(limit);
        }

        Ok(results)
    }

    fn delete(&mut self, record_id: &[u8; 32], current_year: u32, creation_year: u32) -> Result<(), AuditError> {
        let record = self
            .records
            .get(record_id)
            .ok_or(AuditError::RecordNotFound(*record_id))?;

        let record_age_years = current_year.saturating_sub(creation_year);

        // Check all frameworks' retention policies
        for fw in &record.frameworks {
            let policy = retention::get_retention_policy(*fw);
            if policy.is_immutable() {
                return Err(AuditError::ImmutableRecord {
                    framework: fw.name().to_string(),
                });
            }
            if !policy.allows_deletion(record_age_years) {
                if let retention::RetentionPolicy::MinYears(min) = policy {
                    return Err(AuditError::RetentionNotExpired {
                        remaining_years: min - record_age_years,
                    });
                }
            }
        }

        self.records.remove(record_id);
        Ok(())
    }

    fn count(&self) -> usize {
        self.records.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compliance::ComplianceFramework;
    use vcp_types::identifiers::{AgentId, ExecutionId};
    use vcp_types::verification_level::VerificationLevel;

    fn test_agent() -> AgentId {
        AgentId::new([1u8; 32]).expect("non-zero")
    }

    fn other_agent() -> AgentId {
        AgentId::new([5u8; 32]).expect("non-zero")
    }

    fn test_execution() -> ExecutionId {
        ExecutionId::new([2u8; 32]).expect("non-zero")
    }

    fn make_record(timestamp: u64, agent: AgentId, frameworks: Vec<ComplianceFramework>) -> AuditRecord {
        AuditRecord::new(
            timestamp,
            agent,
            test_execution(),
            VerificationLevel::DVPVerified,
            true,
            0.95,
            "test verification".to_string(),
            frameworks,
        )
    }

    #[test]
    fn store_and_retrieve() {
        let mut storage = InMemoryAuditStorage::new();
        let record = make_record(1000, test_agent(), vec![ComplianceFramework::SOC2]);
        storage.store(record).unwrap();
        assert_eq!(storage.count(), 1);

        let results = storage.query(&AuditQuery::new()).unwrap();
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn store_duplicate_fails() {
        let mut storage = InMemoryAuditStorage::new();
        let record = make_record(1000, test_agent(), vec![]);
        storage.store(record.clone()).unwrap();
        let result = storage.store(record);
        assert!(matches!(result, Err(AuditError::DuplicateRecordId(_))));
    }

    #[test]
    fn query_by_agent_id() {
        let mut storage = InMemoryAuditStorage::new();
        storage.store(make_record(1000, test_agent(), vec![])).unwrap();
        storage.store(make_record(2000, other_agent(), vec![])).unwrap();

        let results = storage.query(&AuditQuery::new().with_agent_id(test_agent())).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].agent_id, test_agent());
    }

    #[test]
    fn query_by_time_range() {
        let mut storage = InMemoryAuditStorage::new();
        storage.store(make_record(1000, test_agent(), vec![])).unwrap();
        storage.store(make_record(5000, other_agent(), vec![])).unwrap();
        storage.store(make_record(9000, test_agent(), vec![])).unwrap();

        let results = storage
            .query(&AuditQuery::new().with_time_range(2000, 8000))
            .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].timestamp_ns, 5000);
    }

    #[test]
    fn query_by_framework() {
        let mut storage = InMemoryAuditStorage::new();
        storage.store(make_record(1000, test_agent(), vec![ComplianceFramework::HIPAA])).unwrap();
        storage.store(make_record(2000, other_agent(), vec![ComplianceFramework::SOC2])).unwrap();

        let results = storage
            .query(&AuditQuery::new().with_framework(ComplianceFramework::HIPAA))
            .unwrap();
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn query_no_results() {
        let storage = InMemoryAuditStorage::new();
        let results = storage.query(&AuditQuery::new()).unwrap();
        assert!(results.is_empty());
    }

    #[test]
    fn query_with_limit() {
        let mut storage = InMemoryAuditStorage::new();
        for i in 0..10 {
            storage.store(make_record(i * 1000, test_agent(), vec![])).unwrap();
        }
        let results = storage.query(&AuditQuery::new().with_limit(3)).unwrap();
        assert_eq!(results.len(), 3);
    }

    #[test]
    fn delete_hipaa_before_six_years() {
        let mut storage = InMemoryAuditStorage::new();
        let record = make_record(1000, test_agent(), vec![ComplianceFramework::HIPAA]);
        let id = record.record_id;
        storage.store(record).unwrap();

        // Record created in 2020, current year 2025 → 5 years old → cannot delete
        let result = storage.delete(&id, 2025, 2020);
        assert!(matches!(result, Err(AuditError::RetentionNotExpired { .. })));
        assert_eq!(storage.count(), 1);
    }

    #[test]
    fn delete_hipaa_after_six_years() {
        let mut storage = InMemoryAuditStorage::new();
        let record = make_record(1000, test_agent(), vec![ComplianceFramework::HIPAA]);
        let id = record.record_id;
        storage.store(record).unwrap();

        // Record created in 2020, current year 2026 → 6 years old → can delete
        storage.delete(&id, 2026, 2020).unwrap();
        assert_eq!(storage.count(), 0);
    }

    #[test]
    fn delete_gdpr_immediately() {
        let mut storage = InMemoryAuditStorage::new();
        let record = make_record(1000, test_agent(), vec![ComplianceFramework::GDPR]);
        let id = record.record_id;
        storage.store(record).unwrap();

        storage.delete(&id, 2026, 2026).unwrap();
        assert_eq!(storage.count(), 0);
    }

    #[test]
    fn delete_fda_immutable() {
        let mut storage = InMemoryAuditStorage::new();
        let record = make_record(1000, test_agent(), vec![ComplianceFramework::FDA_21CFR11]);
        let id = record.record_id;
        storage.store(record).unwrap();

        let result = storage.delete(&id, 3000, 2000);
        assert!(matches!(result, Err(AuditError::ImmutableRecord { .. })));
    }

    #[test]
    fn delete_not_found() {
        let mut storage = InMemoryAuditStorage::new();
        let result = storage.delete(&[99u8; 32], 2026, 2020);
        assert!(matches!(result, Err(AuditError::RecordNotFound(_))));
    }

    #[test]
    fn delete_no_frameworks() {
        let mut storage = InMemoryAuditStorage::new();
        let record = make_record(1000, test_agent(), vec![]);
        let id = record.record_id;
        storage.store(record).unwrap();

        storage.delete(&id, 2026, 2026).unwrap();
        assert_eq!(storage.count(), 0);
    }
}
