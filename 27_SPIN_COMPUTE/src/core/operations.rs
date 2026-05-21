//! # SPIN Operations
//!
//! The 16 primitive operations in SPIN are determined by phase relationships (spin ratio γ)
//! between interacting spin-states.

use super::spin_state::{SpinConfig, SpinState};
use thiserror::Error;

/// Errors that can occur during operations.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum OperationError {
    #[error("Incompatible spin-state configurations")]
    IncompatibleConfig,

    #[error("Operation {0} requires even resolution, got N={1}")]
    RequiresEvenResolution(&'static str, u16),

    #[error("Division by zero amplitude")]
    DivisionByZero,
}

/// The 16 primitive operations in SPIN-16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Operation {
    Identity = 0,
    Increment = 1,
    Decrement = 2,
    Negate = 3,
    Mesh = 4,
    Split = 5,
    Amplify = 6,
    Attenuate = 7,
    Conjugate = 8,
    Project = 9,
    Compare = 10,
    Threshold = 11,
    Entangle = 12,
    Collapse = 13,
    Store = 14,
    Halt = 15,
}

impl Operation {
    pub fn from_gamma(gamma: u16, resolution: u16) -> Self {
        let effective_gamma = gamma % resolution.min(16);
        
        match effective_gamma {
            0 => Operation::Identity,
            1 => Operation::Increment,
            2 => Operation::Decrement,
            3 => Operation::Negate,
            4 => Operation::Mesh,
            5 => Operation::Split,
            6 => Operation::Amplify,
            7 => Operation::Attenuate,
            8 => Operation::Conjugate,
            9 => Operation::Project,
            10 => Operation::Compare,
            11 => Operation::Threshold,
            12 => Operation::Entangle,
            13 => Operation::Collapse,
            14 => Operation::Store,
            15 => Operation::Halt,
            _ => unreachable!(),
        }
    }

    pub const fn gamma(&self) -> u8 {
        *self as u8
    }
}

pub fn spin_ratio(s1: &SpinState, s2: &SpinState) -> Result<u16, OperationError> {
    if !s1.is_compatible(s2) {
        return Err(OperationError::IncompatibleConfig);
    }

    let n = s1.resolution();
    let diff = (s1.phase_index() as i32 - s2.phase_index() as i32).rem_euclid(n as i32);
    Ok(diff as u16)
}

pub fn operation_from_states(s1: &SpinState, s2: &SpinState) -> Result<Operation, OperationError> {
    let gamma = spin_ratio(s1, s2)?;
    Ok(Operation::from_gamma(gamma, s1.resolution()))
}

pub fn execute(op: Operation, s1: &SpinState, s2: &SpinState) -> Result<SpinState, OperationError> {
    if !s1.is_compatible(s2) {
        return Err(OperationError::IncompatibleConfig);
    }

    let config = s1.config();
    let n = s1.resolution();
    let m = s1.amplitude_max();

    match op {
        Operation::Identity => Ok(*s2),

        Operation::Increment => {
            let new_phase = (s2.phase_index() + 1) % n;
            Ok(SpinState::new(new_phase, s2.amplitude_index(), config))
        }

        Operation::Decrement => {
            let new_phase = (s2.phase_index() + n - 1) % n;
            Ok(SpinState::new(new_phase, s2.amplitude_index(), config))
        }

        Operation::Negate => {
            if n % 2 != 0 {
                return Err(OperationError::RequiresEvenResolution("Negate", n));
            }
            let new_phase = (s2.phase_index() + n / 2) % n;
            Ok(SpinState::new(new_phase, s2.amplitude_index(), config))
        }

        Operation::Mesh => {
            let new_phase = (s1.phase_index() + s2.phase_index()) % n;
            let amp_product =
                (s1.amplitude_index() as u32 * s2.amplitude_index() as u32) / m as u32;
            Ok(SpinState::new(new_phase, amp_product as u16, config))
        }

        Operation::Split => {
            if s2.amplitude_index() == 0 {
                return Err(OperationError::DivisionByZero);
            }
            let new_phase = (s1.phase_index() + n - s2.phase_index()) % n;
            let amp_quotient = ((s1.amplitude_index() as u32 * m as u32)
                / s2.amplitude_index() as u32)
                .min(m as u32);
            Ok(SpinState::new(new_phase, amp_quotient as u16, config))
        }

        Operation::Amplify => {
            let amp_product =
                (s1.amplitude_index() as u32 * s2.amplitude_index() as u32) / m as u32;
            let new_amp = amp_product.min(m as u32) as u16;
            Ok(SpinState::new(s2.phase_index(), new_amp, config))
        }

        Operation::Attenuate => {
            let amp_product =
                (s1.amplitude_index() as u32 * s2.amplitude_index() as u32) / m as u32;
            Ok(SpinState::new(s2.phase_index(), amp_product as u16, config))
        }

        Operation::Conjugate => {
            let new_phase = (n - s2.phase_index()) % n;
            Ok(SpinState::new(new_phase, s2.amplitude_index(), config))
        }

        Operation::Project => {
            let phase_diff = spin_ratio(s1, s2)?;
            let phase_diff_rad = 2.0 * std::f64::consts::PI * phase_diff as f64 / n as f64;
            let cos_val = phase_diff_rad.cos();

            let projected_amp = (s2.amplitude_normalized() * cos_val.abs()).clamp(0.0, 1.0);
            let new_amp = (projected_amp * m as f64).round() as u16;

            let new_phase = if cos_val < 0.0 {
                (s2.phase_index() + n / 2) % n
            } else {
                s2.phase_index()
            };

            Ok(SpinState::new(new_phase, new_amp, config))
        }

        Operation::Compare => {
            if s1.phase_index() == s2.phase_index()
                && s1.amplitude_index() == s2.amplitude_index()
            {
                Ok(SpinState::unit(0, config))
            } else {
                Ok(SpinState::null(config))
            }
        }

        Operation::Threshold => {
            if s2.amplitude_index() > s1.amplitude_index() {
                Ok(*s2)
            } else {
                Ok(SpinState::null(config))
            }
        }

        Operation::Entangle | Operation::Collapse | Operation::Store | Operation::Halt => Ok(*s2),
    }
}

pub fn apply(s1: &SpinState, s2: &SpinState) -> Result<SpinState, OperationError> {
    let op = operation_from_states(s1, s2)?;
    execute(op, s1, s2)
}

// Logic operations

pub fn logical_and(a: &SpinState, b: &SpinState) -> Result<SpinState, OperationError> {
    if !a.is_compatible(b) {
        return Err(OperationError::IncompatibleConfig);
    }

    let config = a.config();
    let m = a.amplitude_max();
    let result_amp = (a.amplitude_index() as u32 * b.amplitude_index() as u32) / m as u32;

    Ok(SpinState::new(0, result_amp as u16, config))
}

pub fn logical_or(a: &SpinState, b: &SpinState) -> Result<SpinState, OperationError> {
    if !a.is_compatible(b) {
        return Err(OperationError::IncompatibleConfig);
    }

    let config = a.config();
    let result_amp = a.amplitude_index().max(b.amplitude_index());

    Ok(SpinState::new(0, result_amp, config))
}

pub fn logical_not(a: &SpinState) -> SpinState {
    let config = a.config();
    let m = a.amplitude_max();
    let result_amp = m - a.amplitude_index();

    SpinState::new(0, result_amp, config)
}

pub fn logical_nand(a: &SpinState, b: &SpinState) -> Result<SpinState, OperationError> {
    let and_result = logical_and(a, b)?;
    Ok(logical_not(&and_result))
}

pub fn logical_xor(a: &SpinState, b: &SpinState) -> Result<SpinState, OperationError> {
    let or_result = logical_or(a, b)?;
    let and_result = logical_and(a, b)?;
    let not_and = logical_not(&and_result);
    logical_and(&or_result, &not_and)
}
