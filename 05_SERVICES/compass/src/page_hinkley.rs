use serde::{Deserialize, Serialize};

/// Page-Hinkley change-point detector.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageHinkleyDetector {
    pub cumulative_sum: f64,
    pub minimum_sum: f64,
    pub sample_count: u64,
    pub running_mean: f64,
    /// Magnitude of change to detect (sensitivity)
    pub delta: f64,
    /// Detection threshold
    pub lambda: f64,
    pub signal_count: u32,
}

impl PageHinkleyDetector {
    pub fn new() -> Self {
        Self {
            cumulative_sum: 0.0,
            minimum_sum: 0.0,
            sample_count: 0,
            running_mean: 0.0,
            delta: 0.005,
            lambda: 50.0,
            signal_count: 0,
        }
    }

    /// Update with a new observation. Returns true if change detected.
    pub fn update(&mut self, observation: f64) -> bool {
        self.sample_count += 1;
        self.running_mean += (observation - self.running_mean) / self.sample_count as f64;
        self.cumulative_sum += observation - self.running_mean - self.delta;
        self.minimum_sum = f64::min(self.minimum_sum, self.cumulative_sum);
        let signal = (self.cumulative_sum - self.minimum_sum) > self.lambda;
        if signal { self.signal_count += 1; }
        signal
    }

    pub fn reset(&mut self) {
        self.cumulative_sum = 0.0;
        self.minimum_sum = 0.0;
    }
}

impl Default for PageHinkleyDetector {
    fn default() -> Self { Self::new() }
}
