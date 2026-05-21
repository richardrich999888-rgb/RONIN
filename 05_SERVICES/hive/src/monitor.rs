use std::collections::{HashMap, HashSet};
use crate::hyperloglog::HyperLogLog;
use crate::types::{SwarmAggregateState, SwarmAlert, SwarmMemberUpdate, SwarmPolicy};

pub struct SwarmMonitor {
    pub policy: SwarmPolicy,
    pub members: HashSet<String>,
    pub resource_sketch: HyperLogLog,
    pub aggregate_cost: u64,
    pub member_resource_overlap: HashMap<String, Vec<String>>,
}

impl SwarmMonitor {
    pub fn new(policy: SwarmPolicy) -> Self {
        Self {
            policy,
            members: HashSet::new(),
            resource_sketch: HyperLogLog::new(),
            aggregate_cost: 0,
            member_resource_overlap: HashMap::new(),
        }
    }

    /// Update swarm state with a member's action. Returns any alerts triggered.
    pub fn update(&mut self, update: &SwarmMemberUpdate) -> Vec<SwarmAlert> {
        self.members.insert(update.agent_id.clone());
        for r in &update.resources_accessed {
            self.resource_sketch.add(r);
        }
        self.aggregate_cost += update.cost_cents;
        self.member_resource_overlap.entry(update.agent_id.clone())
            .or_default()
            .extend(update.resources_accessed.iter().cloned());

        let mut alerts = Vec::new();

        // Check aggregate resource cardinality
        let est = self.resource_sketch.estimate();
        if est > self.policy.max_unique_resources {
            alerts.push(SwarmAlert {
                swarm_id: self.policy.swarm_id.clone(),
                alert_type: "resource_cardinality_exceeded".to_owned(),
                detail: format!("~{} unique resources > limit {}", est, self.policy.max_unique_resources),
            });
        }

        // Check aggregate cost
        if self.aggregate_cost > self.policy.max_aggregate_cost_cents {
            alerts.push(SwarmAlert {
                swarm_id: self.policy.swarm_id.clone(),
                alert_type: "aggregate_cost_exceeded".to_owned(),
                detail: format!("{}c > limit {}c", self.aggregate_cost, self.policy.max_aggregate_cost_cents),
            });
        }

        // Implicit coordination detection: multiple members accessing same resource
        let resource_counts: HashMap<String, usize> = self.member_resource_overlap.values()
            .flat_map(|rs| rs.iter().map(|r| r.clone()))
            .fold(HashMap::new(), |mut m, r| { *m.entry(r).or_insert(0) += 1; m });
        let coordinated: Vec<&String> = resource_counts.iter()
            .filter(|(_, &count)| count >= 3) // 3+ members accessing same resource = coordination signal
            .map(|(r, _)| r).collect();
        if !coordinated.is_empty() {
            alerts.push(SwarmAlert {
                swarm_id: self.policy.swarm_id.clone(),
                alert_type: "implicit_coordination_detected".to_owned(),
                detail: format!("{} resources accessed by 3+ members", coordinated.len()),
            });
        }

        alerts
    }

    pub fn aggregate_state(&self) -> SwarmAggregateState {
        let violations: Vec<String> = vec![];
        SwarmAggregateState {
            swarm_id: self.policy.swarm_id.clone(),
            member_count: self.members.len(),
            approx_unique_resources: self.resource_sketch.estimate(),
            aggregate_cost_cents: self.aggregate_cost,
            policy_violations: violations,
        }
    }
}
