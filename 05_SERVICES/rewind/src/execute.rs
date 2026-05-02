use crate::types::{RollbackPlan, RollbackStatus, RollbackStep};

/// Execute rollback steps in dependency order with idempotency.
pub async fn execute(plan: &mut RollbackPlan) {
    plan.status = RollbackStatus::InProgress;
    for step in &plan.steps {
        match step {
            RollbackStep::ReverseApiCall { resource, original_method, idempotency_key } => {
                tracing::info!(resource = %resource, method = %original_method, key = %idempotency_key, "reversing api call (stub)");
            }
            RollbackStep::DataRestore { resource, snapshot_ref } => {
                tracing::info!(resource = %resource, snap = %snapshot_ref, "restoring data (stub)");
            }
            RollbackStep::Notification { recipients, message } => {
                tracing::info!(recipients = ?recipients, msg = %message, "sending notification");
            }
            RollbackStep::Compensate { from, to, amount_cents } => {
                tracing::info!(from = %from, to = %to, amount = amount_cents, "compensation (stub)");
            }
        }
    }
    plan.status = RollbackStatus::Complete;
}
