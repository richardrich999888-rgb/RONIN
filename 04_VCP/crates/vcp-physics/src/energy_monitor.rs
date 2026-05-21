//! Energy monitoring trait and mock implementation.
//!
//! Provides the `EnergyMonitor` trait that abstracts over different
//! hardware power measurement backends (NVML, RAPL, ROCm SMI).
//! A `MockEnergyMonitor` is provided for testing.

use crate::errors::PhysicsError;
use crate::landauer::EnergyMeasurementMethod;
use crate::thermodynamic::PowerSample;

/// Result of an energy measurement session.
#[derive(Debug, Clone)]
pub struct EnergySamples {
    /// Total energy consumed during the measurement (joules).
    pub total_energy_joules: f64,
    /// Duration of measurement (nanoseconds).
    pub duration_ns: u64,
    /// Raw power samples collected during measurement.
    pub power_samples: Vec<PowerSample>,
    /// Operating temperature during measurement (kelvin).
    pub temperature_kelvin: f64,
}

/// Trait for energy measurement providers.
///
/// Implementations: `NvmlMonitor` (production), `MockEnergyMonitor` (testing).
/// Production implementations would integrate with hardware APIs.
pub trait EnergyMonitor: Send + Sync {
    /// Start energy measurement.
    fn start(&mut self) -> Result<(), PhysicsError>;

    /// Stop measurement and return results.
    fn stop(&mut self) -> Result<EnergySamples, PhysicsError>;

    /// Get measurement method identifier.
    fn method(&self) -> EnergyMeasurementMethod;
}

/// Mock energy monitor for testing.
///
/// Returns configurable energy, duration, and temperature values
/// without requiring actual hardware access.
pub struct MockEnergyMonitor {
    energy_joules: f64,
    duration_ns: u64,
    temperature_kelvin: f64,
    started: bool,
}

impl MockEnergyMonitor {
    /// Create a new mock energy monitor with specified parameters.
    pub fn new(energy_joules: f64, duration_ns: u64, temperature_kelvin: f64) -> Self {
        Self {
            energy_joules,
            duration_ns,
            temperature_kelvin,
            started: false,
        }
    }
}

impl EnergyMonitor for MockEnergyMonitor {
    fn start(&mut self) -> Result<(), PhysicsError> {
        if self.started {
            return Err(PhysicsError::MonitorAlreadyStarted);
        }
        self.started = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<EnergySamples, PhysicsError> {
        if !self.started {
            return Err(PhysicsError::MonitorNotStarted);
        }
        self.started = false;

        // Generate synthetic power samples (constant power over duration)
        let power_watts = if self.duration_ns > 0 {
            self.energy_joules / (self.duration_ns as f64 / 1e9)
        } else {
            0.0
        };

        let num_samples = 10;
        let dt_ns = self.duration_ns / (num_samples - 1).max(1);
        let power_samples: Vec<PowerSample> = (0..num_samples)
            .map(|i| PowerSample {
                timestamp_ns: i * dt_ns,
                watts: power_watts,
            })
            .collect();

        Ok(EnergySamples {
            total_energy_joules: self.energy_joules,
            duration_ns: self.duration_ns,
            power_samples,
            temperature_kelvin: self.temperature_kelvin,
        })
    }

    fn method(&self) -> EnergyMeasurementMethod {
        EnergyMeasurementMethod::Mock
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_monitor_start_stop() {
        let mut monitor = MockEnergyMonitor::new(100.0, 1_000_000_000, 340.0);
        monitor.start().unwrap();
        let samples = monitor.stop().unwrap();
        assert!((samples.total_energy_joules - 100.0).abs() < f64::EPSILON);
        assert_eq!(samples.duration_ns, 1_000_000_000);
        assert!((samples.temperature_kelvin - 340.0).abs() < f64::EPSILON);
    }

    #[test]
    fn mock_monitor_double_start() {
        let mut monitor = MockEnergyMonitor::new(100.0, 1_000_000_000, 340.0);
        monitor.start().unwrap();
        let result = monitor.start();
        assert!(matches!(result, Err(PhysicsError::MonitorAlreadyStarted)));
    }

    #[test]
    fn mock_monitor_stop_without_start() {
        let mut monitor = MockEnergyMonitor::new(100.0, 1_000_000_000, 340.0);
        let result = monitor.stop();
        assert!(matches!(result, Err(PhysicsError::MonitorNotStarted)));
    }

    #[test]
    fn mock_monitor_generates_samples() {
        let mut monitor = MockEnergyMonitor::new(100.0, 1_000_000_000, 340.0);
        monitor.start().unwrap();
        let samples = monitor.stop().unwrap();
        assert_eq!(samples.power_samples.len(), 10);
        // Power should be ~100W (100J / 1s)
        for sample in &samples.power_samples {
            assert!((sample.watts - 100.0).abs() < f64::EPSILON);
        }
    }

    #[test]
    fn mock_monitor_method() {
        let monitor = MockEnergyMonitor::new(100.0, 1_000_000_000, 340.0);
        assert_eq!(monitor.method(), EnergyMeasurementMethod::Mock);
    }

    #[test]
    fn mock_monitor_restart() {
        let mut monitor = MockEnergyMonitor::new(100.0, 1_000_000_000, 340.0);
        monitor.start().unwrap();
        monitor.stop().unwrap();
        // Should be able to start again
        monitor.start().unwrap();
        let samples = monitor.stop().unwrap();
        assert!((samples.total_energy_joules - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn mock_monitor_power_calculation() {
        // 500J over 5 seconds = 100W
        let mut monitor = MockEnergyMonitor::new(500.0, 5_000_000_000, 300.0);
        monitor.start().unwrap();
        let samples = monitor.stop().unwrap();
        for s in &samples.power_samples {
            assert!((s.watts - 100.0).abs() < f64::EPSILON);
        }
    }
}
