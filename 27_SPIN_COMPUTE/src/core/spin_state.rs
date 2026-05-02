//! # Spin State
//!
//! Fundamental unit of computation in the SPIN paradigm.
//! A spin-state is represented as a quantized complex number with magnitude (amplitude)
//! and phase (rotational position).

use std::f64::consts::PI;
use std::fmt;

/// Quantized spin-state representation.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpinState {
    phase: u16,
    amplitude: u16,
    resolution: u16,
    amplitude_max: u16,
}

/// Standard configurations for common use cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinConfig {
    Spin2,
    Spin4,
    Spin8,
    Spin16,
    Spin256,
    Custom { resolution: u16, amplitude_max: u16 },
}

impl SpinConfig {
    #[inline]
    pub const fn resolution(&self) -> u16 {
        match self {
            SpinConfig::Spin2 => 2,
            SpinConfig::Spin4 => 4,
            SpinConfig::Spin8 => 8,
            SpinConfig::Spin16 => 16,
            SpinConfig::Spin256 => 256,
            SpinConfig::Custom { resolution, .. } => *resolution,
        }
    }

    #[inline]
    pub const fn amplitude_max(&self) -> u16 {
        match self {
            SpinConfig::Spin2 => 2,
            SpinConfig::Spin4 => 4,
            SpinConfig::Spin8 => 8,
            SpinConfig::Spin16 => 16,
            SpinConfig::Spin256 => 256,
            SpinConfig::Custom { amplitude_max, .. } => *amplitude_max,
        }
    }
}

impl SpinState {
    pub fn new(phase: u16, amplitude: u16, config: SpinConfig) -> Self {
        let resolution = config.resolution();
        let amplitude_max = config.amplitude_max();

        Self {
            phase: phase % resolution,
            amplitude: amplitude.min(amplitude_max),
            resolution,
            amplitude_max,
        }
    }

    #[inline]
    pub fn null(config: SpinConfig) -> Self {
        Self::new(0, 0, config)
    }

    #[inline]
    pub fn unit(phase: u16, config: SpinConfig) -> Self {
        Self::new(phase, config.amplitude_max(), config)
    }

    #[inline]
    pub const fn phase_index(&self) -> u16 {
        self.phase
    }

    #[inline]
    pub const fn amplitude_index(&self) -> u16 {
        self.amplitude
    }

    #[inline]
    pub const fn resolution(&self) -> u16 {
        self.resolution
    }

    #[inline]
    pub const fn amplitude_max(&self) -> u16 {
        self.amplitude_max
    }

    #[inline]
    pub fn phase_radians(&self) -> f64 {
        2.0 * PI * (self.phase as f64) / (self.resolution as f64)
    }

    #[inline]
    pub fn amplitude_normalized(&self) -> f64 {
        (self.amplitude as f64) / (self.amplitude_max as f64)
    }

    #[inline]
    pub const fn is_null(&self) -> bool {
        self.amplitude == 0
    }

    #[inline]
    pub const fn is_unit(&self) -> bool {
        self.amplitude == self.amplitude_max
    }

    #[inline]
    pub fn real(&self) -> f64 {
        self.amplitude_normalized() * self.phase_radians().cos()
    }

    #[inline]
    pub fn imag(&self) -> f64 {
        self.amplitude_normalized() * self.phase_radians().sin()
    }

    pub fn config(&self) -> SpinConfig {
        match (self.resolution, self.amplitude_max) {
            (2, 2) => SpinConfig::Spin2,
            (4, 4) => SpinConfig::Spin4,
            (8, 8) => SpinConfig::Spin8,
            (16, 16) => SpinConfig::Spin16,
            (256, 256) => SpinConfig::Spin256,
            (r, a) => SpinConfig::Custom {
                resolution: r,
                amplitude_max: a,
            },
        }
    }

    #[inline]
    pub fn is_compatible(&self, other: &SpinState) -> bool {
        self.resolution == other.resolution && self.amplitude_max == other.amplitude_max
    }
}

impl fmt::Debug for SpinState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SpinState{{k={}, m={}, N={}, M={}}}",
            self.phase, self.amplitude, self.resolution, self.amplitude_max
        )
    }
}

/// Compact encoding for SPIN-256 (16-bit representation).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SpinState256(u16);

impl SpinState256 {
    #[inline]
    pub const fn new(phase: u8, amplitude: u8) -> Self {
        Self(((phase as u16) << 8) | (amplitude as u16))
    }

    #[inline]
    pub const fn raw(&self) -> u16 {
        self.0
    }

    #[inline]
    pub const fn phase(&self) -> u8 {
        (self.0 >> 8) as u8
    }

    #[inline]
    pub const fn amplitude(&self) -> u8 {
        self.0 as u8
    }

    #[inline]
    pub fn to_spin_state(&self) -> SpinState {
        SpinState::new(self.phase() as u16, self.amplitude() as u16, SpinConfig::Spin256)
    }
}

impl From<SpinState256> for SpinState {
    fn from(compact: SpinState256) -> Self {
        compact.to_spin_state()
    }
}
