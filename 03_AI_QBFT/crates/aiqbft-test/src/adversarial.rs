#[cfg(test)]
mod tests {
    use crate::runner::HardScenarioRunner;
    use crate::scenarios;

    #[test]
    fn test_hard_it02_byzantine_leader() {
        let scenario = scenarios::scenario_byzantine_leader();
        let mut runner = HardScenarioRunner::new(scenario);
        let result = runner.run();

        println!("IT-02 Result: {:?}", result);
        assert!(
            result.finalized_blocks > 0,
            "System must finalize blocks even with 1 Byzantine node"
        );
        assert_eq!(
            result.safety_violations, 0,
            "Safety must NOT be violated under Byzantine leader"
        );
    }

    #[test]
    fn test_hard_it07_network_partition() {
        let scenario = scenarios::scenario_network_partition();
        let mut runner = HardScenarioRunner::new(scenario);
        let result = runner.run();

        println!("IT-07 Result: {:?}", result);
        assert!(
            result.finalized_blocks > 0,
            "System must finalize blocks during partial partition"
        );
        assert_eq!(
            result.safety_violations, 0,
            "No forks allowed during partition"
        );
    }

    #[test]
    fn test_hard_it08_pqc_forgery() {
        let scenario = scenarios::scenario_pqc_forgery();
        let mut runner = HardScenarioRunner::new(scenario);
        let result = runner.run();

        println!("IT-08 Result: {:?}", result);
        // Under forgery, we expect 0 finalized blocks because the messages are rejected
        // if the leader is the one forging.
        assert_eq!(result.safety_violations, 0);
    }
}
