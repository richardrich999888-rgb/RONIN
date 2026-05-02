//! SPIN Operations - Phase-determined computation
//! 
//! Operations in SPIN are NOT selected by opcodes. They are DETERMINED by
//! phase relationships between interacting spin-states.
//! 
//! This is the core novelty: THE OPERATION IS THE RELATIONSHIP.
//! 
//! PATENT CLAIM: A method for selecting computational operations based on
//! phase difference (spin ratio) between rotational states, eliminating
//! the need for opcode tables or instruction fetch.

use crate::spin_state::SpinState;

/// The 16 primitive operations of SPIN-16
/// 
/// Each operation corresponds to a specific spin ratio γ ∈ [0, 15]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinOp {
    /// γ=0: Identity - S₂ unchanged
    Identity,
    /// γ=1: Increment - Rotate S₂ phase by +1
    Increment,
    /// γ=2: Decrement - Rotate S₂ phase by -1
    Decrement,
    /// γ=3: Negate - θ₂ → (θ₂ + π) mod 2π
    Negate,
    /// γ=4: Mesh - Complex multiply (⊗)
    Mesh,
    /// γ=5: Split - Complex divide (⊘)
    Split,
    /// γ=6: Amplify - r₂ → min(r₂ × r₁, 1)
    Amplify,
    /// γ=7: Attenuate - r₂ → r₂ × r₁
    Attenuate,
    /// γ=8: Conjugate - θ₂ → -θ₂
    Conjugate,
    /// γ=9: Project - r₂ → r₂ × cos(θ₁ - θ₂)
    Project,
    /// γ=10: Compare - Output 1 if equal, 0 otherwise
    Compare,
    /// γ=11: Threshold - Output S₂ if r₂ > r₁, else NULL
    Threshold,
    /// γ=12: Entangle - Link states (⧓)
    Entangle,
    /// γ=13: Collapse - Resolve entanglement (⧔)
    Collapse,
    /// γ=14: Store - Write to spin-cell
    Store,
    /// γ=15: Halt - Terminate evolution
    Halt,
}

/// Map spin ratio γ to operation
/// 
/// PATENT CLAIM: Phase-to-operation mapping table wherein each discrete
/// phase difference value deterministically selects a computational operation.
pub fn op_from_gamma(gamma: u16) -> SpinOp {
    match gamma % 16 {
        0  => SpinOp::Identity,
        1  => SpinOp::Increment,
        2  => SpinOp::Decrement,
        3  => SpinOp::Negate,
        4  => SpinOp::Mesh,
        5  => SpinOp::Split,
        6  => SpinOp::Amplify,
        7  => SpinOp::Attenuate,
        8  => SpinOp::Conjugate,
        9  => SpinOp::Project,
        10 => SpinOp::Compare,
        11 => SpinOp::Threshold,
        12 => SpinOp::Entangle,
        13 => SpinOp::Collapse,
        14 => SpinOp::Store,
        15 => SpinOp::Halt,
        _  => unreachable!(),
    }
}

/// Apply operation to spin-states
/// 
/// a: The operator spin-state (determines operation via γ)
/// b: The operand spin-state (receives the operation)
/// 
/// Returns: Result spin-state
pub fn apply(op: SpinOp, a: SpinState, b: SpinState) -> SpinState {
    match op {
        SpinOp::Identity => b,

        SpinOp::Increment => {
            SpinState::new((b.phase + 1) % b.n, b.amplitude, b.n, b.m)
        }

        SpinOp::Decrement => {
            SpinState::new((b.phase + b.n - 1) % b.n, b.amplitude, b.n, b.m)
        }

        SpinOp::Negate => {
            assert!(b.n % 2 == 0, "NEGATE requires even phase resolution");
            SpinState::new((b.phase + b.n / 2) % b.n, b.amplitude, b.n, b.m)
        }

        SpinOp::Mesh => {
            // S₁ ⊗ S₂ = (r₁ × r₂, (θ₁ + θ₂) mod 2π)
            let amp = (a.amplitude as u32 * b.amplitude as u32) / b.m as u32;
            SpinState::new(
                (a.phase + b.phase) % b.n,
                amp as u16,
                b.n,
                b.m,
            )
        }

        SpinOp::Split => {
            // Complex divide (inverse of Mesh)
            if a.amplitude == 0 {
                SpinState::zero(b.n, b.m)
            } else {
                let amp = (b.amplitude as u32 * b.m as u32) / a.amplitude as u32;
                let amp = amp.min(b.m as u32) as u16;
                let phase = (b.phase + b.n - a.phase) % b.n;
                SpinState::new(phase, amp, b.n, b.m)
            }
        }

        SpinOp::Amplify => {
            // r₂ → min(r₂ × r₁, 1) - keeps phase, multiplies amplitude
            let amp = (a.amplitude as u32 * b.amplitude as u32) / b.m as u32;
            SpinState::new(b.phase, amp.min(b.m as u32) as u16, b.n, b.m)
        }

        SpinOp::Attenuate => {
            // r₂ → r₂ × r₁ - same as amplify but no clamping
            let amp = (a.amplitude as u32 * b.amplitude as u32) / b.m as u32;
            SpinState::new(b.phase, amp as u16, b.n, b.m)
        }

        SpinOp::Conjugate => {
            // θ₂ → -θ₂ (mod N)
            SpinState::new((b.n - b.phase) % b.n, b.amplitude, b.n, b.m)
        }

        SpinOp::Project => {
            // r₂ → r₂ × cos(θ₁ - θ₂)
            // For quantized: approximate with discrete cosine
            let diff = a.spin_ratio(&b);
            let cos_approx = discrete_cosine(diff, b.n);
            let amp = (b.amplitude as i32 * cos_approx) / (b.m as i32);
            let amp = amp.max(0) as u16;
            SpinState::new(b.phase, amp, b.n, b.m)
        }

        SpinOp::Compare => {
            if a == b {
                SpinState::unit(b.n, b.m)
            } else {
                SpinState::zero(b.n, b.m)
            }
        }

        SpinOp::Threshold => {
            // Conditional execution primitive
            if b.amplitude > a.amplitude {
                b
            } else {
                SpinState::zero(b.n, b.m)
            }
        }

        // Entangle, Collapse, Store, Halt are handled at engine level
        SpinOp::Entangle | SpinOp::Collapse | SpinOp::Store | SpinOp::Halt => b,
    }
}

/// Discrete cosine approximation for quantized phases
/// Returns value in range [-M, M]
fn discrete_cosine(phase_diff: u16, n: u16) -> i32 {
    // cos(2πk/N) approximated as discrete table
    // For simplicity, use 4-quadrant approximation
    let quarter = n / 4;
    let half = n / 2;
    let phase_diff_i32 = phase_diff as i32;
    let quarter_i32 = quarter as i32;
    let half_i32 = half as i32;
    let n_i32 = n as i32;
    
    if phase_diff <= quarter {
        // First quadrant: cos goes from 1 to 0
        n_i32 - (phase_diff_i32 * 4)
    } else if phase_diff <= half {
        // Second quadrant: cos goes from 0 to -1
        -((phase_diff_i32 - quarter_i32) * 4)
    } else if phase_diff <= half + quarter {
        // Third quadrant: cos goes from -1 to 0
        -(((half_i32 + quarter_i32) - phase_diff_i32) * 4) - n_i32
    } else {
        // Fourth quadrant: cos goes from 0 to 1
        (phase_diff_i32 - half_i32 - quarter_i32) * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gamma_to_op() {
        assert_eq!(op_from_gamma(0), SpinOp::Identity);
        assert_eq!(op_from_gamma(4), SpinOp::Mesh);
        assert_eq!(op_from_gamma(6), SpinOp::Amplify);
        assert_eq!(op_from_gamma(15), SpinOp::Halt);
    }

    #[test]
    fn test_mesh_operation() {
        let a = SpinState::new(2, 8, 16, 16);
        let b = SpinState::new(3, 8, 16, 16);
        let result = apply(SpinOp::Mesh, a, b);
        
        assert_eq!(result.phase, 5); // 2 + 3 = 5
        assert_eq!(result.amplitude, 4); // 8 * 8 / 16 = 4
    }

    #[test]
    fn test_negate_operation() {
        let a = SpinState::zero(16, 16);
        let b = SpinState::new(2, 16, 16, 16);
        let result = apply(SpinOp::Negate, a, b);
        
        assert_eq!(result.phase, 10); // 2 + 8 = 10
        assert_eq!(result.amplitude, 16);
    }

    #[test]
    fn test_threshold_operation() {
        let threshold = SpinState::new(0, 8, 16, 16);
        let above = SpinState::new(0, 12, 16, 16);
        let below = SpinState::new(0, 4, 16, 16);
        
        let result_above = apply(SpinOp::Threshold, threshold, above);
        let result_below = apply(SpinOp::Threshold, threshold, below);
        
        assert_eq!(result_above, above); // Passes through
        assert!(result_below.is_null()); // Blocked
    }
}
