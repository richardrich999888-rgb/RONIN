use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use crate::deadman::DeadmanSwitch;
use crate::types::{ContextPackage, EscalationRecord, EscalationRequest, EscalationStatus};

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

pub fn create_escalation(req: &EscalationRequest, context: ContextPackage) -> EscalationRecord {
    let dm = DeadmanSwitch::new();
    let timeout = dm.compute_timeout(req.delegation_depth);
    EscalationRecord {
        escalation_id: format!("esc_{}", &Uuid::new_v4().to_string().replace('-', "")[..12]),
        agent_id: req.agent_id.clone(),
        class: req.class,
        trigger_reason: req.trigger_reason.clone(),
        status: EscalationStatus::Active,
        created_at_ms: now_ms(),
        timeout_ms: timeout.as_millis() as u64,
        deadman_action: req.class.deadman_action().to_owned(),
        context_package: context,
        delegation_depth: req.delegation_depth,
        root_principal: req.root_principal.clone(),
    }
}

pub struct EscalationStore { pub records: HashMap<String, EscalationRecord> }

impl EscalationStore {
    pub fn new() -> Self { Self { records: HashMap::new() } }
    pub fn insert(&mut self, r: EscalationRecord) -> String {
        let id = r.escalation_id.clone(); self.records.insert(id.clone(), r); id
    }
    pub fn get(&self, id: &str) -> Option<&EscalationRecord> { self.records.get(id) }
    pub fn active_count(&self) -> usize {
        self.records.values().filter(|r| r.status == EscalationStatus::Active).count()
    }
}
