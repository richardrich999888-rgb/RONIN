fn ph_update(cum: &mut f64, min: &mut f64, count: &mut u64, mean: &mut f64, delta: f64, lambda: f64, obs: f64) -> bool {
    *count += 1;
    *mean += (obs - *mean) / *count as f64;
    *cum += obs - *mean - delta;
    *min = f64::min(*min, *cum);
    (*cum - *min) > lambda
}

#[test]
fn test_page_hinkley_detects_abrupt_change() {
    let (mut cum, mut min, mut count, mut mean) = (0.0f64, 0.0f64, 0u64, 0.0f64);
    let mut detected = false;
    // Feed stable signal then abrupt shift
    for _ in 0..50 { ph_update(&mut cum, &mut min, &mut count, &mut mean, 0.005, 50.0, 0.0); }
    for _ in 0..200 {
        if ph_update(&mut cum, &mut min, &mut count, &mut mean, 0.005, 50.0, 5.0) {
            detected = true;
            break;
        }
    }
    assert!(detected, "Page-Hinkley must detect abrupt change");
}

#[test]
fn test_page_hinkley_no_detection_stable() {
    let (mut cum, mut min, mut count, mut mean) = (0.0f64, 0.0f64, 0u64, 0.0f64);
    let mut detected = false;
    for _ in 0..50 {
        if ph_update(&mut cum, &mut min, &mut count, &mut mean, 0.005, 50.0, 0.0) {
            detected = true;
        }
    }
    assert!(!detected, "Page-Hinkley must not trigger on stable signal (50 samples)");
}

#[test]
fn test_page_hinkley_running_mean_converges() {
    let (mut cum, mut min, mut count, mut mean) = (0.0f64, 0.0f64, 0u64, 0.0f64);
    for _ in 0..1000 { ph_update(&mut cum, &mut min, &mut count, &mut mean, 0.0, 1e9, 1.0); }
    assert!((mean - 1.0).abs() < 0.01, "running mean must converge to signal mean");
}
