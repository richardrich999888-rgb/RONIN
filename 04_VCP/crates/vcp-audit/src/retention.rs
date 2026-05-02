//! Per-framework retention policies.
//!
//! Each compliance framework has specific rules about how long audit
//! records must be retained and whether they can be deleted.

use crate::compliance::ComplianceFramework;

/// Retention policy for a compliance framework.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetentionPolicy {
    /// Record must be retained for at least N years.
    MinYears(u32),
    /// Record can be deleted on request (GDPR right-to-erasure).
    DeletionCapable,
    /// Record is immutable (cannot be deleted ever).
    Immutable,
}

impl RetentionPolicy {
    /// Whether this policy allows deletion at the given age (in years).
    pub fn allows_deletion(&self, record_age_years: u32) -> bool {
        match self {
            Self::MinYears(min) => record_age_years >= *min,
            Self::DeletionCapable => true,
            Self::Immutable => false,
        }
    }

    /// Whether this policy requires the record to be immutable.
    pub fn is_immutable(&self) -> bool {
        matches!(self, Self::Immutable)
    }
}

/// Get the retention policy for a compliance framework.
pub fn get_retention_policy(framework: ComplianceFramework) -> RetentionPolicy {
    match framework {
        ComplianceFramework::SOC2 => RetentionPolicy::MinYears(7),
        ComplianceFramework::HIPAA => RetentionPolicy::MinYears(6),
        ComplianceFramework::GDPR => RetentionPolicy::DeletionCapable,
        ComplianceFramework::PCI_DSS => RetentionPolicy::MinYears(1),
        ComplianceFramework::FDA_21CFR11 => RetentionPolicy::Immutable,
        ComplianceFramework::FINRA => RetentionPolicy::MinYears(6),
        ComplianceFramework::EU_AI_ACT => RetentionPolicy::MinYears(10),
        ComplianceFramework::ISO_42001 => RetentionPolicy::MinYears(3),
        ComplianceFramework::NIST_AI_RMF => RetentionPolicy::MinYears(3),
    }
}

/// Check if a record can be deleted given all applicable frameworks.
///
/// Returns `true` only if ALL applicable frameworks allow deletion
/// at the record's current age.
pub fn can_delete(frameworks: &[ComplianceFramework], record_age_years: u32) -> bool {
    if frameworks.is_empty() {
        return true;
    }
    frameworks.iter().all(|fw| {
        get_retention_policy(*fw).allows_deletion(record_age_years)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hipaa_six_year_retention() {
        let policy = get_retention_policy(ComplianceFramework::HIPAA);
        assert_eq!(policy, RetentionPolicy::MinYears(6));
        assert!(!policy.allows_deletion(5));
        assert!(policy.allows_deletion(6));
        assert!(policy.allows_deletion(7));
    }

    #[test]
    fn gdpr_deletion_capable() {
        let policy = get_retention_policy(ComplianceFramework::GDPR);
        assert_eq!(policy, RetentionPolicy::DeletionCapable);
        assert!(policy.allows_deletion(0));
        assert!(policy.allows_deletion(100));
    }

    #[test]
    fn fda_immutable() {
        let policy = get_retention_policy(ComplianceFramework::FDA_21CFR11);
        assert_eq!(policy, RetentionPolicy::Immutable);
        assert!(!policy.allows_deletion(0));
        assert!(!policy.allows_deletion(100));
        assert!(policy.is_immutable());
    }

    #[test]
    fn eu_ai_act_ten_year_retention() {
        let policy = get_retention_policy(ComplianceFramework::EU_AI_ACT);
        assert_eq!(policy, RetentionPolicy::MinYears(10));
        assert!(!policy.allows_deletion(9));
        assert!(policy.allows_deletion(10));
    }

    #[test]
    fn can_delete_empty_frameworks() {
        assert!(can_delete(&[], 0));
    }

    #[test]
    fn can_delete_gdpr_only() {
        assert!(can_delete(&[ComplianceFramework::GDPR], 0));
    }

    #[test]
    fn cannot_delete_hipaa_before_six_years() {
        assert!(!can_delete(&[ComplianceFramework::HIPAA], 5));
    }

    #[test]
    fn can_delete_hipaa_after_six_years() {
        assert!(can_delete(&[ComplianceFramework::HIPAA], 6));
    }

    #[test]
    fn cannot_delete_fda_ever() {
        assert!(!can_delete(&[ComplianceFramework::FDA_21CFR11], 999));
    }

    #[test]
    fn multi_framework_strictest_wins() {
        // GDPR allows deletion, HIPAA requires 6 years
        assert!(!can_delete(
            &[ComplianceFramework::GDPR, ComplianceFramework::HIPAA],
            5
        ));
        assert!(can_delete(
            &[ComplianceFramework::GDPR, ComplianceFramework::HIPAA],
            6
        ));
    }

    #[test]
    fn multi_framework_immutable_always_wins() {
        assert!(!can_delete(
            &[ComplianceFramework::GDPR, ComplianceFramework::FDA_21CFR11],
            999
        ));
    }
}
