//! VCP Compliance Audit Trail.
//!
//! Provides audit record storage, compliance framework tagging,
//! retention policies, and query capabilities.

pub mod compliance;
pub mod errors;
pub mod query;
pub mod record;
pub mod retention;
pub mod storage;

pub use compliance::ComplianceFramework;
pub use errors::AuditError;
pub use record::AuditRecord;
pub use storage::{AuditStorage, InMemoryAuditStorage};
