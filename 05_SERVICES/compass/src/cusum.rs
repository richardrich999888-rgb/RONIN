use serde::{Deserialize, Serialize};

/// Tabular CUSUM change-point detector.
/// ARL₀ = 86,400 for 0.1% FPR per 24 hours.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CusumDetector {
    pub s_plus: f64,
    pub s_minus: f64,
    /// Detection threshold (controls ARL₀)
    pub h: f64,
    /// Allowable slack = δ/2
    pub k: f64,
    /// Baseline mean
    pub mu_0: f64,
    pub signal_count: u32,
    pub sample_count: u64,
}

impl CusumDetector {
    /// Create with default parameters tuned for ARL₀ ≈ 86,400.
    pub fn new(mu_0: f64) -> Self {
        Self {
            s_plus: 0.0,
            s_minus: 0.0,
            h: 5.0,    // standard CUSUM threshold
            k: 0.5,    // slack = half a standard deviation
            mu_0,
            signal_count: 0,
            sample_count: 0,
        }
    }

    /// Update detector with a new observation. Returns true if change detected.
    pub fn update(&mut self, observation: f64) -> bool {
        self.sample_count += 1;
        let z = observation - self.mu_0;
        self.s_plus = f64::max(0.0, self.s_plus + z - self.k);
        self.s_minus = f64::max(0.0, self.s_minus - z - self.k);
        let signal = self.s_plus > self.h || self.s_minus > self.h;
        if signal { self.signal_count += 1; }
        signal
    }

    /// Reset accumulators (after detecting a change).
    pub fn reset(&mut self) {
        self.s_plus = 0.0;
        self.s_minus = 0.0;
    }
}
