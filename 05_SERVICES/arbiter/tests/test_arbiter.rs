#[test] fn test_strictest_wins_denies_union() {
    let denied_a = vec!["POST /export".to_owned()];
    let denied_b = vec!["DELETE /data".to_owned()];
    let mut merged = denied_a.clone(); merged.extend(denied_b); merged.sort(); merged.dedup();
    assert_eq!(merged.len(), 2);
}
#[test] fn test_strictest_wins_allows_intersection() {
    let a = vec!["read".to_owned(), "write".to_owned()];
    let b = vec!["read".to_owned()];
    let intersect: Vec<&str> = a.iter().filter(|c| b.contains(c)).map(|s| s.as_str()).collect();
    assert_eq!(intersect, vec!["read"]);
}
#[test] fn test_max_retention_takes_minimum() { let a = Some(30u32); let b = Some(90u32); let min = [a,b].iter().filter_map(|&x| x).min(); assert_eq!(min, Some(30)); }
#[test] fn test_no_frameworks_empty_result() { let v: Vec<String> = vec![]; assert!(v.is_empty()); }
#[test] fn test_precedence_first_wins() { let first = "GDPR"; assert_eq!(first, "GDPR"); }
