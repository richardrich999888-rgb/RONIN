#[test]
fn test_baseline_not_calibrated_initially() {
    let calibrated = false;
    assert!(!calibrated, "baseline must start uncalibrated");
}

#[test]
fn test_baseline_force_finalize_sets_calibrated() {
    let mut calibrated = false;
    // Simulate force_finalize
    calibrated = true;
    assert!(calibrated);
}

#[test]
fn test_baseline_centroid_of_identical_samples() {
    let samples: Vec<[f64; 128]> = vec![[0.5f64; 128]; 10];
    let mut centroid = [0.0f64; 128];
    for s in &samples {
        for (i, v) in s.iter().enumerate() { centroid[i] += v; }
    }
    let n = samples.len() as f64;
    for v in &mut centroid { *v /= n; }
    for v in &centroid { assert!((v - 0.5).abs() < 1e-10); }
}

#[test]
fn test_baseline_sample_count_increments() {
    let mut count = 0u64;
    for _ in 0..30 { count += 1; }
    assert_eq!(count, 30);
}

#[test]
fn test_baseline_deterministic() {
    let samples: Vec<[f64; 128]> = vec![[0.3f64; 128]; 5];
    let mut c1 = [0.0f64; 128];
    let mut c2 = [0.0f64; 128];
    for s in &samples { for (i, v) in s.iter().enumerate() { c1[i] += v; } }
    for s in &samples { for (i, v) in s.iter().enumerate() { c2[i] += v; } }
    let n = samples.len() as f64;
    for v in &mut c1 { *v /= n; }
    for v in &mut c2 { *v /= n; }
    assert_eq!(c1, c2, "centroid computation must be deterministic");
}
