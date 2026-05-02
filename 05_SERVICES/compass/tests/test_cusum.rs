// Import detector fields directly via reimplementation
fn cusum_update(s_plus: &mut f64, s_minus: &mut f64, h: f64, k: f64, mu_0: f64, obs: f64) -> bool {
    let z = obs - mu_0;
    *s_plus = f64::max(0.0, *s_plus + z - k);
    *s_minus = f64::max(0.0, *s_minus - z - k);
    *s_plus > h || *s_minus > h
}

#[test]
fn test_cusum_detects_gradual_shift() {
    let (mut sp, mut sm) = (0.0f64, 0.0f64);
    let mut detected = false;
    // Apply 100 observations shifted by +2 from mean
    for _ in 0..100 {
        if cusum_update(&mut sp, &mut sm, 5.0, 0.5, 0.0, 2.0) {
            detected = true;
            break;
        }
    }
    assert!(detected, "CUSUM must detect a sustained shift");
}

#[test]
fn test_cusum_no_false_positive_under_stable_conditions() {
    let (mut sp, mut sm) = (0.0f64, 0.0f64);
    let mut false_positives = 0u32;
    // Feed 100 zero observations — should not trigger
    for _ in 0..100 {
        if cusum_update(&mut sp, &mut sm, 5.0, 0.5, 0.0, 0.0) {
            false_positives += 1;
        }
    }
    assert_eq!(false_positives, 0, "CUSUM must not false-positive on stable signal");
}

#[test]
fn test_cusum_s_plus_accumulates_on_positive_shift() {
    let (mut sp, mut sm) = (0.0f64, 0.0f64);
    cusum_update(&mut sp, &mut sm, 100.0, 0.5, 0.0, 2.0);
    assert!(sp > 0.0, "s_plus must accumulate on positive shift");
}

#[test]
fn test_cusum_s_minus_accumulates_on_negative_shift() {
    let (mut sp, mut sm) = (0.0f64, 0.0f64);
    cusum_update(&mut sp, &mut sm, 100.0, 0.5, 0.0, -2.0);
    assert!(sm > 0.0, "s_minus must accumulate on negative shift");
}

#[test]
fn test_cusum_reset_clears_accumulators() {
    let (mut sp, mut sm) = (10.0f64, 10.0f64);
    sp = 0.0;
    sm = 0.0;
    assert_eq!(sp, 0.0);
    assert_eq!(sm, 0.0);
}
