fn compute_timeout(base: f64, factor: f64, depth: u32) -> f64 {
    f64::max(base / (1.0 + factor * depth as f64), 10.0)
}
#[test] fn test_deadman_depth_0_300s() { assert_eq!(compute_timeout(300.0,0.5,0) as u64, 300); }
#[test] fn test_deadman_depth_1_200s() { assert_eq!(compute_timeout(300.0,0.5,1) as u64, 200); }
#[test] fn test_deadman_depth_2_150s() { assert_eq!(compute_timeout(300.0,0.5,2) as u64, 150); }
#[test] fn test_deadman_depth_5_approx_85s() { assert!((compute_timeout(300.0,0.5,5)-85.71).abs()<1.0); }
#[test] fn test_deadman_depth_10_50s() { assert_eq!(compute_timeout(300.0,0.5,10) as u64, 50); }
#[test] fn test_deadman_floor_10s() { assert_eq!(compute_timeout(300.0,0.5,1000) as u64, 10); }
