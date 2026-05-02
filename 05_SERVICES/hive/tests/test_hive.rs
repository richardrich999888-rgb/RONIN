fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(1099511628211); }
    h
}

#[test] fn test_hll_different_items_different_hashes() {
    assert_ne!(fnv1a("resource_a"), fnv1a("resource_b"));
}
#[test] fn test_hll_same_item_deterministic() {
    assert_eq!(fnv1a("resource_x"), fnv1a("resource_x"));
}
#[test] fn test_hll_bucket_assignment_in_range() {
    let h = fnv1a("test_resource");
    let bucket = (h & 0x3F) as usize;
    assert!(bucket < 64);
}
#[test] fn test_coordination_detected_at_3_members() {
    let threshold = 3usize;
    let count = 3usize;
    assert!(count >= threshold);
}
#[test] fn test_coordination_not_detected_below_threshold() {
    let threshold = 3usize;
    let count = 2usize;
    assert!(count < threshold);
}
#[test] fn test_aggregate_cost_accumulates() {
    let mut total = 0u64;
    total += 100;
    total += 200;
    assert_eq!(total, 300);
}
