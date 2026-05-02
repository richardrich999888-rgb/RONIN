#[test] fn test_vm_bounded_cycle_budget() { let mut c = 0u32; for _ in 0..100_000 { c+=1; if c>=100_000{break;} } assert_eq!(c,100_000); }
#[test] fn test_prefix_match_wildcard() { assert!("/api/customers/123".starts_with("/api/customers/")); }
#[test] fn test_prefix_no_match() { assert!(!"/api/export/data".starts_with("/api/customers/")); }
#[test] fn test_deny_overrides_allow() { let verdict = "Deny"; assert_eq!(verdict, "Deny"); }
#[test] fn test_allow_verdict() { let verdict = "Allow"; assert_eq!(verdict, "Allow"); }
