use crate::types::{PolicyFramework, PolicyRule, ReconciliationStrategy, ReconciledPolicy};

/// Lattice-theoretic policy reconciliation (NM-J1).
/// StrictestWins: for each category, take the union of denials and intersection of allowances.
pub fn reconcile(frameworks: &[PolicyFramework], strategy: &ReconciliationStrategy) -> ReconciledPolicy {
    let mut all_categories: Vec<String> = frameworks.iter()
        .flat_map(|f| f.rules.iter().map(|r| r.category.clone()))
        .collect();
    all_categories.sort();
    all_categories.dedup();

    let mut conflicts = 0u32;
    let effective_rules: Vec<PolicyRule> = all_categories.iter().map(|cat| {
        let rules: Vec<&PolicyRule> = frameworks.iter()
            .flat_map(|f| f.rules.iter().filter(|r| &r.category == cat))
            .collect();

        if rules.len() > 1 { conflicts += 1; }

        match strategy {
            ReconciliationStrategy::StrictestWins | ReconciliationStrategy::MostRestrictive => {
                // Union of all denied, intersection of all allowed
                let mut denied: Vec<String> = rules.iter().flat_map(|r| r.denied.iter().cloned()).collect();
                denied.sort(); denied.dedup();
                let allowed: Vec<String> = if rules.is_empty() { vec![] } else {
                    let mut base = rules[0].allowed.clone();
                    for r in rules.iter().skip(1) {
                        base.retain(|a| r.allowed.contains(a));
                    }
                    base
                };
                let max_ret = rules.iter().filter_map(|r| r.max_retention_days).min();
                PolicyRule { category: cat.clone(), allowed, denied, max_retention_days: max_ret }
            }
            ReconciliationStrategy::Precedence => {
                // First framework wins
                rules.into_iter().next().cloned().unwrap_or(PolicyRule { category: cat.clone(), allowed: vec![], denied: vec![], max_retention_days: None })
            }
        }
    }).collect();

    ReconciledPolicy {
        frameworks_applied: frameworks.iter().map(|f| f.name.clone()).collect(),
        strategy: strategy.clone(),
        effective_rules,
        conflicts_resolved: conflicts,
    }
}
