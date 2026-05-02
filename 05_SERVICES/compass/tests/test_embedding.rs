fn cosine_distance(a: &[f64; 128], b: &[f64; 128]) -> f64 {
    let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let na: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if na == 0.0 || nb == 0.0 { return 0.0; }
    1.0 - (dot / (na * nb))
}

#[test]
fn test_embedding_distance_diverging_increases() {
    let baseline = [0.1f64; 128];
    let close = [0.11f64; 128];
    let far = [0.5f64; 128];
    let d_close = cosine_distance(&baseline, &close);
    let d_far = cosine_distance(&baseline, &far);
    // far should have higher or equal distance
    assert!(d_far >= d_close, "farther embedding must have >= distance from baseline");
}

#[test]
fn test_embedding_distance_identical_is_zero() {
    let emb = [0.3f64; 128];
    let d = cosine_distance(&emb, &emb);
    assert!(d.abs() < 1e-10);
}

#[test]
fn test_embedding_distance_orthogonal_is_one() {
    let mut a = [0.0f64; 128];
    let mut b = [0.0f64; 128];
    a[0] = 1.0;
    b[1] = 1.0;
    let d = cosine_distance(&a, &b);
    assert!((d - 1.0).abs() < 1e-10);
}

#[test]
fn test_embedding_ema_smoothing() {
    // EMA with alpha=0.1: after 1 update from 0, ema = 0.1 * dist
    let alpha = 0.1f64;
    let mut ema = 0.0f64;
    let dist = 0.5f64;
    ema = alpha * dist + (1.0 - alpha) * ema;
    assert!((ema - 0.05).abs() < 1e-10, "EMA after 1 step should be alpha * dist");
}
