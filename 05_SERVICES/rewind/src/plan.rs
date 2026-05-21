use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use crate::types::{RollbackPlan, RollbackRequest, RollbackStatus, RollbackStep};

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

/// Build a dependency-ordered rollback plan (NM-R1).
pub fn build_plan(req: &RollbackRequest) -> RollbackPlan {
    let steps: Vec<RollbackStep> = req.action_ids.iter().rev().map(|id| {
        RollbackStep::ReverseApiCall {
            resource: id.clone(),
            original_method: "POST".to_owned(),
            idempotency_key: Uuid::new_v4().to_string(),
        }
    }).chain(std::iter::once(RollbackStep::Notification {
        recipients: vec![req.agent_id.clone()],
        message: format!("Rollback complete for {} actions. Reason: {}", req.action_ids.len(), req.reason),
    })).collect();

    RollbackPlan {
        rollback_id: format!("rwnd_{}", &Uuid::new_v4().to_string().replace('-', "")[..12]),
        agent_id: req.agent_id.clone(),
        steps,
        status: RollbackStatus::Pending,
        created_at_ms: now_ms(),
    }
}
