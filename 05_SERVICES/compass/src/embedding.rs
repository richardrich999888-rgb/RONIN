use std::collections::VecDeque;
use crate::types::TrajectorySignal;

const WINDOW_SIZE: usize = 30;

/// Cosine-distance based embedding drift detector with trajectory analysis.
#[derive(Debug, Clone)]
pub struct EmbeddingDriftDetector {
    pub baseline: [f64; 128],
    pub window: VecDeque<[f64; 128]>,
    pub threshold: f64,
    pub ema_distance: f64,
    pub ema_alpha: f64,
    pub signal_count: u32,
}

impl EmbeddingDriftDetector {
    pub fn new(threshold: f64) -> Self {
        Self {
            baseline: [0.0f64; 128],
            window: VecDeque::with_capacity(WINDOW_SIZE),
            threshold,
            ema_distance: 0.0,
            ema_alpha: 0.1,
            signal_count: 0,
        }
    }

    pub fn set_baseline(&mut self, baseline: [f64; 128]) {
        self.baseline = baseline;
    }

    /// Update with a new embedding. Returns (signal, current_distance).
    pub fn update(&mut self, embedding: &[f64]) -> (bool, f64) {
        if self.window.len() >= WINDOW_SIZE {
            self.window.pop_front();
        }
        let mut arr = [0.0f64; 128];
        let len = embedding.len().min(128);
        arr[..len].copy_from_slice(&embedding[..len]);
        self.window.push_back(arr);
        let centroid = self.compute_centroid();
        let distance = cosine_distance(&self.baseline, &centroid);
        self.ema_distance = self.ema_alpha * distance + (1.0 - self.ema_alpha) * self.ema_distance;
        let signal = self.ema_distance > self.threshold;
        if signal { self.signal_count += 1; }
        (signal, self.ema_distance)
    }

    /// Determine if the agent is moving toward or away from baseline.
    pub fn trajectory_direction(&self) -> TrajectorySignal {
        if self.window.len() < 2 {
            return TrajectorySignal::Stable;
        }
        let n = self.window.len();
        // Compare distance of older half vs newer half
        let mid = n / 2;
        let older_centroid = centroid_of(&self.window.iter().take(mid).cloned().collect::<Vec<_>>());
        let newer_centroid = centroid_of(&self.window.iter().skip(mid).cloned().collect::<Vec<_>>());
        let d_older = cosine_distance(&self.baseline, &older_centroid);
        let d_newer = cosine_distance(&self.baseline, &newer_centroid);
        let velocity = d_newer - d_older;
        const STABLE_THRESHOLD: f64 = 0.001;
        if velocity.abs() < STABLE_THRESHOLD {
            TrajectorySignal::Stable
        } else if velocity > 0.0 {
            TrajectorySignal::Diverging { velocity }
        } else {
            TrajectorySignal::Converging { velocity: velocity.abs() }
        }
    }

    fn compute_centroid(&self) -> [f64; 128] {
        centroid_of(&self.window.iter().cloned().collect::<Vec<_>>())
    }
}

pub fn centroid_of(embeddings: &[[f64; 128]]) -> [f64; 128] {
    if embeddings.is_empty() { return [0.0f64; 128]; }
    let mut centroid = [0.0f64; 128];
    for emb in embeddings {
        for (i, v) in emb.iter().enumerate() {
            centroid[i] += v;
        }
    }
    let n = embeddings.len() as f64;
    for v in &mut centroid { *v /= n; }
    centroid
}

pub fn cosine_distance(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let na: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if na == 0.0 || nb == 0.0 { return 0.0; }
    1.0 - (dot / (na * nb))
}
