//! Physics-specific error types.

/// Errors that can occur during physics-based verification.
#[derive(Debug, thiserror::Error)]
pub enum PhysicsError {
    /// Measured energy is below the Landauer floor — physically impossible.
    #[error("Landauer violation: measured energy {measured} J < floor {floor} J")]
    LandauerViolation {
        /// Energy actually measured (joules).
        measured: f64,
        /// Computed Landauer floor (joules).
        floor: f64,
    },

    /// Computation rate exceeds the Margolus-Levitin ceiling.
    #[error("Margolus-Levitin violation: rate {rate} ops/s exceeds ceiling {ceiling} ops/s")]
    MargolusLevitinViolation {
        /// Claimed computation rate (ops/s).
        rate: f64,
        /// Physical ceiling (ops/s).
        ceiling: f64,
    },

    /// Temperature value is negative (physically impossible in most contexts).
    #[error("Negative temperature: {0} K")]
    NegativeTemperature(f64),

    /// Energy value is negative.
    #[error("Negative energy: {0} J")]
    NegativeEnergy(f64),

    /// Radius value is negative.
    #[error("Negative radius: {0} m")]
    NegativeRadius(f64),

    /// Probability value is outside the valid range (0, 1].
    #[error("Invalid probability: {0} (must be in (0, 1])")]
    InvalidProbability(f64),

    /// Insufficient data samples for the requested computation.
    #[error("Insufficient samples: need {needed}, got {got}")]
    InsufficientSamples {
        /// Minimum number of samples required.
        needed: usize,
        /// Actual number of samples provided.
        got: usize,
    },

    /// Two arrays or sequences have mismatched lengths.
    #[error("Length mismatch: {a} vs {b}")]
    LengthMismatch {
        /// Length of the first sequence.
        a: usize,
        /// Length of the second sequence.
        b: usize,
    },

    /// Energy monitor has not been started.
    #[error("Monitor not started")]
    MonitorNotStarted,

    /// Energy monitor is already running.
    #[error("Monitor already started")]
    MonitorAlreadyStarted,

    /// Duration is zero (division by zero in rate computation).
    #[error("Zero duration: cannot compute rate")]
    ZeroDuration,
}
