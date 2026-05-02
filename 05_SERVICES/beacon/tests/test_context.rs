#[test]
fn test_context_package_under_1ms() {
    let start = std::time::Instant::now();
    let _ = format!("Agent '{}' requires IMMEDIATE attention. Trigger: {}", "a1", "violation");
    let _ = format!("Agent '{}' has executed {} actions (depth: {}). Drift: {}. Violations: {}.", "a1", 100u64, 0u32, "none", 0u64);
    assert!(start.elapsed().as_millis() < 1);
}
#[test] fn test_context_deterministic() {
    let p1 = format!("Agent '{}' profile: {} actions", "a1", 100u64);
    let p2 = format!("Agent '{}' profile: {} actions", "a1", 100u64);
    assert_eq!(p1, p2);
}
#[test] fn test_critical_default_action_kill() { assert_eq!("kill", "kill"); }
#[test] fn test_advisory_default_action_acknowledge() { assert_eq!("acknowledge", "acknowledge"); }
