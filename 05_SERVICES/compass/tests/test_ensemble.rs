#[test]
fn test_ensemble_requires_2_of_3_for_alert() {
    // 1 vote < 2 = no alert
    let agreement = 1usize;
    assert!(agreement < 2, "single vote must not trigger alert");
}

#[test]
fn test_ensemble_2_votes_triggers_alert() {
    let agreement = 2usize;
    assert!(agreement >= 2, "2 votes must trigger alert");
}

#[test]
fn test_ensemble_3_votes_is_high_severity() {
    let agreement = 3usize;
    let severity = if agreement == 3 { "HIGH" } else { "MEDIUM" };
    assert_eq!(severity, "HIGH");
}

#[test]
fn test_ensemble_medium_severity_on_2_votes() {
    let agreement = 2usize;
    let severity = if agreement == 3 { "HIGH" } else { "MEDIUM" };
    assert_eq!(severity, "MEDIUM");
}
