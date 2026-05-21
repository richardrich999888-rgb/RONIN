//! Spin State - The fundamental unit of SPIN computation
//! 
//! A spin-state is represented by magnitude (amplitude) and phase.
//! Phase IS the execution descriptor - this is the core novelty.
//! 
//! PATENT CLAIM: A method for representing computational state as quantized 
//! rotational phase with amplitude, wherein phase determines operation selection.

/// Fundamental unit of SPIN computation
/// 
/// Represents 𝓢 = r · e^(iθ) in quantized form for digital simulation.
/// - Phase k ∈ [0, N-1] represents θ = 2πk/N
/// - Amplitude m ∈ [0, M] represents r = m/M
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct SpinState {
    /// Phase index k ∈ [0, N-1], representing θ = 2πk/N radians
    pub phase: u16,
    /// Amplitude index m ∈ [0, M], representing r = m/M
    pub amplitude: u16,
    /// Phase resolution (N discrete levels)
    pub n: u16,
    /// Amplitude resolution (M discrete levels)
    pub m: u16,
}

impl SpinState {
    /// Create a new spin-state with validation
    /// 
    /// # Panics
    /// Panics if phase >= n or amplitude > m
    pub fn new(phase: u16, amplitude: u16, n: u16, m: u16) -> Self {
        assert!(phase < n, "Phase {} must be < N {}", phase, n);
        assert!(amplitude <= m, "Amplitude {} must be <= M {}", amplitude, m);
        Self { phase, amplitude, n, m }
    }

    /// Create a zero (NULL) spin-state - no information
    pub fn zero(n: u16, m: u16) -> Self {
        Self { phase: 0, amplitude: 0, n, m }
    }

    /// Create a unit spin-state - full magnitude at phase 0
    pub fn unit(n: u16, m: u16) -> Self {
        Self { phase: 0, amplitude: m, n, m }
    }

    /// Create spin-state from compact SPIN-256 encoding
    /// Bits 15-8: phase, Bits 7-0: amplitude
    pub fn from_compact_256(encoded: u16) -> Self {
        let phase = (encoded >> 8) as u16;
        let amplitude = (encoded & 0xFF) as u16;
        Self { phase, amplitude, n: 256, m: 256 }
    }

    /// Encode to compact SPIN-256 format
    pub fn to_compact_256(&self) -> u16 {
        assert!(self.n == 256 && self.m == 256);
        ((self.phase as u16) << 8) | (self.amplitude as u16)
    }

    /// Compute spin ratio γ(self, other) = (θ_self - θ_other) mod N
    /// 
    /// PATENT CLAIM: The spin ratio determines which operation executes,
    /// replacing traditional opcode-based instruction selection.
    pub fn spin_ratio(&self, other: &Self) -> u16 {
        assert_eq!(self.n, other.n, "Spin states must have same phase resolution");
        (self.phase + self.n - other.phase) % self.n
    }

    /// Check if this spin-state is aligned with another within tolerance
    /// 
    /// PATENT CLAIM: Alignment predicate for local verification without global consensus
    pub fn is_aligned(&self, other: &Self, epsilon_steps: u16) -> bool {
        let diff = self.spin_ratio(other);
        diff <= epsilon_steps || diff >= (self.n - epsilon_steps)
    }

    /// Get phase as radians (for visualization only)
    pub fn phase_radians(&self) -> f64 {
        2.0 * std::f64::consts::PI * (self.phase as f64) / (self.n as f64)
    }

    /// Get amplitude as normalized [0, 1] (for visualization only)
    pub fn amplitude_normalized(&self) -> f64 {
        (self.amplitude as f64) / (self.m as f64)
    }

    /// Check if this is a NULL state (zero amplitude)
    pub fn is_null(&self) -> bool {
        self.amplitude == 0
    }

    /// Check if this is a unit state (full amplitude)
    pub fn is_unit(&self) -> bool {
        self.amplitude == self.m
    }
}

impl Default for SpinState {
    fn default() -> Self {
        // SPIN-16 default
        Self::zero(16, 16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spin_ratio() {
        let a = SpinState::new(5, 16, 16, 16);
        let b = SpinState::new(3, 16, 16, 16);
        assert_eq!(a.spin_ratio(&b), 2);
    }

    #[test]
    fn test_alignment() {
        let a = SpinState::new(0, 16, 16, 16);
        let b = SpinState::new(1, 16, 16, 16);
        let c = SpinState::new(8, 16, 16, 16);
        
        assert!(a.is_aligned(&b, 1));  // Within tolerance
        assert!(!a.is_aligned(&c, 1)); // Not aligned
    }

    #[test]
    fn test_compact_encoding() {
        let s = SpinState::new(42, 128, 256, 256);
        let encoded = s.to_compact_256();
        let decoded = SpinState::from_compact_256(encoded);
        assert_eq!(s, decoded);
    }
}
