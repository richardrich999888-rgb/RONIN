/// Cascade escalation up the delegation chain.
pub fn cascade_principal(chain: &[String], current_depth: u32) -> Option<String> {
    let next = current_depth.saturating_sub(1) as usize;
    chain.get(next).cloned()
}
