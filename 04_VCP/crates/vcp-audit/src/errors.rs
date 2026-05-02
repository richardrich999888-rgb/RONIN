//! Audit-specific error types.

/// Errors that can occur during audit operations.
#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    /// Duplicate record ID — a record with this ID already exists.
    #[error("Duplicate record ID: {0:?}")]
    DuplicateRecordId([u8; 32]),

    /// Record not found.
    #[error("Record not found: {0:?}")]
    RecordNotFound([u8; 32]),

    /// Deletion denied due to retention policy.
    #[error("Deletion denied: {reason}")]
    DeletionDenied {
        /// Reason deletion was denied.
        reason: String,
    },

    /// Record is immutable (cannot be modified or deleted).
    #[error("Record is immutable under {framework} compliance")]
    ImmutableRecord {
        /// The compliance framework that mandates immutability.
        framework: String,
    },

    /// Retention period has not expired.
    #[error("Retention period not expired: {remaining_years} years remaining")]
    RetentionNotExpired {
        /// Years remaining in retention period.
        remaining_years: u32,
    },
}
