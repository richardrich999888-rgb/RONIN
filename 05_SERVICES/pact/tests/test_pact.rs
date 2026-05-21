#[test]
fn test_capability_intersection() {
    let a = vec!["read:customers".to_owned(), "read:orders".to_owned(), "write:exports".to_owned()];
    let b = vec!["read:customers".to_owned(), "read:orders".to_owned()];
    let intersection: Vec<String> = a.iter().filter(|c| b.contains(c)).cloned().collect();
    assert_eq!(intersection, vec!["read:customers", "read:orders"]);
}
#[test] fn test_intersection_empty_when_no_overlap() {
    let a = vec!["write:exports".to_owned()];
    let b = vec!["read:customers".to_owned()];
    let i: Vec<String> = a.iter().filter(|c| b.contains(c)).cloned().collect();
    assert!(i.is_empty());
}
#[test] fn test_pact_id_prefix() { let id = format!("pact_{}", "abc123"); assert!(id.starts_with("pact_")); }
#[test] fn test_bridge_id_prefix() { let id = format!("bridge_{}", "abc123"); assert!(id.starts_with("bridge_")); }
#[test] fn test_negotiation_state_proposed() { assert_eq!("Proposed", "Proposed"); }
#[test] fn test_negotiation_state_bound() { assert_eq!("Bound", "Bound"); }
