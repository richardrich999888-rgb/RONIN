use std::time::{Duration, Instant};
use crate::embedding::centroid_of;

/// 30-minute calibration window for baseline computation.
pub struct BaselineCalibrator {
    samples: Vec<[f64; 128]>,
    started_at: Option<Instant>,
    calibration_window: Duration,
    pub calibrated: bool,
    pub baseline: [f64; 128],
}

impl BaselineCalibrator {
    pub fn new() -> Self {
        Self {
            samples: Vec::new(),
            started_at: None,
            calibration_window: Duration::from_secs(30 * 60),
            calibrated: false,
            baseline: [0.0f64; 128],
        }
    }

    /// Add a sample. Returns true when calibration is complete.
    pub fn add_sample(&mut self, embedding: impl AsRef<[f64]>) -> bool {
        if self.calibrated { return true; }
        if self.started_at.is_none() {
            self.started_at = Some(Instant::now());
        }
        let s = embedding.as_ref();
        let mut arr = [0.0f64; 128];
        let len = s.len().min(128);
        arr[..len].copy_from_slice(&s[..len]);
        self.samples.push(arr);
        let elapsed = self.started_at.unwrap().elapsed();
        if elapsed >= self.calibration_window {
            self.finalize();
            return true;
        }
        false
    }

    /// Force calibration with current samples (for testing / root admin).
    pub fn force_finalize(&mut self) {
        self.finalize();
    }

    fn finalize(&mut self) {
        if !self.samples.is_empty() {
            self.baseline = centroid_of(&self.samples);
        }
        self.calibrated = true;
    }

    pub fn sample_count(&self) -> u64 {
        self.samples.len() as u64
    }
}

impl Default for BaselineCalibrator {
    fn default() -> Self { Self::new() }
}
