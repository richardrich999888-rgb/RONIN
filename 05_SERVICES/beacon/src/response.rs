use crate::types::{EscalationStatus, HumanResponse};

pub fn process_response(r: &HumanResponse) -> Result<EscalationStatus, String> {
    if r.responder.is_empty() { return Err("responder identity required".into()); }
    if r.action.is_empty() { return Err("action required".into()); }
    Ok(EscalationStatus::Resolved)
}
