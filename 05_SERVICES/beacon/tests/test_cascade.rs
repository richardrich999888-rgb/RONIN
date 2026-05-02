#[test]
fn test_cascade_up_chain() {
    let chain = vec!["root".to_owned(), "org".to_owned(), "team".to_owned()];
    assert_eq!(chain.get(1usize).cloned(), Some("org".to_owned()));
}
#[test] fn test_cascade_empty_chain_none() {
    let chain: Vec<String> = vec![];
    assert_eq!(chain.get(0usize).cloned(), None);
}
#[test] fn test_cascade_depth_0_saturates() {
    let depth: u32 = 0;
    assert_eq!(depth.saturating_sub(1), 0);
}
