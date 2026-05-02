use std::time::Duration;

/// Depth-aware deadman switch timeout: base / (1 + factor * depth), floor 10s.
pub struct DeadmanSwitch {
    base_timeout: Duration,
    depth_factor: f64,
}

impl DeadmanSwitch {
    pub fn new() -> Self {
        Self { base_timeout: Duration::from_secs(300), depth_factor: 0.5 }
    }
    pub fn compute_timeout(&self, delegation_depth: u32) -> Duration {
        let secs = self.base_timeout.as_secs_f64()
            / (1.0 + self.depth_factor * delegation_depth as f64);
        Duration::from_secs_f64(f64::max(secs, 10.0))
    }
}

impl Default for DeadmanSwitch { fn default() -> Self { Self::new() } }
