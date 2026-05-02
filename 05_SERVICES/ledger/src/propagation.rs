/// Delegation-chain cost propagation (NM-E1).
/// Returns (principal, amount_cents) for each ancestor.
pub fn propagate(total_cents: u64, chain: &[String]) -> Vec<(String, u64)> {
    if chain.is_empty() { return vec![]; }
    chain.iter().enumerate().map(|(i, p)| {
        let share = total_cents / ((i as u64 + 1) * chain.len() as u64);
        (p.clone(), share)
    }).collect()
}
