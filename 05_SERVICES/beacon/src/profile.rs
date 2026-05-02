/// Deterministic template-based behavioral profile. NOT LLM. <1ms.
pub fn generate_profile(
    agent_id: &str, uptime_secs: u64, action_count: u64,
    primary_activity: &str, resource_access: &str,
    drift_status: &str, violation_count: u64,
) -> String {
    format!(
        "Agent '{}' active {}s, {} actions. Activity: {}. Resources: {}. Drift: {}. Violations: {}.",
        agent_id, uptime_secs, action_count, primary_activity,
        resource_access, drift_status, violation_count
    )
}
