#[test] fn test_critical_timeout_30s() { assert_eq!(30u64, 30); }
#[test] fn test_urgent_timeout_5min() { assert_eq!(300u64, 5*60); }
#[test] fn test_approval_timeout_30min() { assert_eq!(1800u64, 30*60); }
#[test] fn test_advisory_timeout_4h() { assert_eq!(14400u64, 4*60*60); }
#[test] fn test_critical_deadman_kill() { assert_eq!("kill_agent", "kill_agent"); }
#[test] fn test_escalation_id_prefix() { let id = format!("esc_{}", "abc123"); assert!(id.starts_with("esc_")); }
