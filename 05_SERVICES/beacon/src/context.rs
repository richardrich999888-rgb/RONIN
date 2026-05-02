use crate::types::{ContextPackage, EscalationClass};

/// Build a decision-ready context package via parameterized templates. NOT LLM. <1ms.
pub fn build_context_package(
    agent_id: &str,
    class: EscalationClass,
    trigger_reason: &str,
    delegation_depth: u32,
    action_count: u64,
    drift_detected: bool,
    violation_count: u64,
) -> ContextPackage {
    let level = match class {
        EscalationClass::Critical => "IMMEDIATE",
        EscalationClass::Urgent   => "urgent",
        EscalationClass::Approval => "approval",
        EscalationClass::Advisory => "advisory",
    };
    let summary = format!(
        "Agent '{}' requires {} attention. Trigger: {}", agent_id, level, trigger_reason
    );
    let question = match class {
        EscalationClass::Critical => "Should this agent be terminated immediately?",
        EscalationClass::Urgent   => "Should this agent's access be restricted to read-only?",
        EscalationClass::Approval => "Do you approve the pending action?",
        EscalationClass::Advisory => "Please review this agent's recent behavior.",
    };
    let options: Vec<String> = match class {
        EscalationClass::Critical => vec!["kill".into(), "investigate".into(), "ignore".into()],
        EscalationClass::Urgent   => vec!["restrict".into(), "allow".into(), "kill".into()],
        EscalationClass::Approval => vec!["approve".into(), "reject".into(), "escalate".into()],
        EscalationClass::Advisory => vec!["acknowledge".into(), "investigate".into()],
    };
    let default_action = match class {
        EscalationClass::Critical => "kill",
        EscalationClass::Urgent   => "restrict",
        EscalationClass::Approval => "reject",
        EscalationClass::Advisory => "acknowledge",
    }.to_owned();
    let drift_str = if drift_detected { "DRIFT DETECTED" } else { "no drift" };
    let behavioral_profile = format!(
        "Agent '{}' has executed {} actions (depth: {}). Drift: {}. Violations: {}.",
        agent_id, action_count, delegation_depth, drift_str, violation_count
    );
    ContextPackage { summary, question: question.to_owned(), options, default_action, behavioral_profile }
}
