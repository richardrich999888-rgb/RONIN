//! Clock port implementations for AI-QBFT.
//!
//! Provides both a real system clock (production) and a controllable
//! test clock (deterministic testing per RULE 3).

use aiqbft_core::ports::ClockPort;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// System clock backed by `std::time::SystemTime`.
///
/// Used in production. Not suitable for deterministic tests.
pub struct SystemClock;

impl SystemClock {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl ClockPort for SystemClock {
    fn now_millis(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }

    fn elapsed_since(&self, start_millis: u64) -> Duration {
        let now = self.now_millis();
        if now > start_millis {
            Duration::from_millis(now - start_millis)
        } else {
            Duration::ZERO
        }
    }
}

/// Controllable test clock for deterministic testing (RULE 3).
///
/// Time only advances when explicitly told to via `advance()`.
pub struct TestClock {
    current: AtomicU64,
}

impl TestClock {
    /// Create a test clock starting at the given timestamp.
    pub fn new(start_millis: u64) -> Self {
        Self {
            current: AtomicU64::new(start_millis),
        }
    }

    /// Advance the clock by the given number of milliseconds.
    pub fn advance(&self, millis: u64) {
        self.current.fetch_add(millis, Ordering::SeqCst);
    }

    /// Set the clock to an exact timestamp.
    pub fn set(&self, millis: u64) {
        self.current.store(millis, Ordering::SeqCst);
    }
}

impl ClockPort for TestClock {
    fn now_millis(&self) -> u64 {
        self.current.load(Ordering::SeqCst)
    }

    fn elapsed_since(&self, start_millis: u64) -> Duration {
        let now = self.now_millis();
        if now > start_millis {
            Duration::from_millis(now - start_millis)
        } else {
            Duration::ZERO
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_clock_monotonic() {
        let clock = SystemClock::new();
        let t1 = clock.now_millis();
        let t2 = clock.now_millis();
        assert!(t2 >= t1, "System clock should be monotonic");
    }

    #[test]
    fn test_system_clock_reasonable_timestamp() {
        let clock = SystemClock::new();
        let now = clock.now_millis();
        // Should be after 2024-01-01 (1704067200000 ms)
        assert!(now > 1_704_067_200_000);
    }

    #[test]
    fn test_system_clock_elapsed() {
        let clock = SystemClock::new();
        let start = clock.now_millis();
        // Elapsed should be non-negative
        let elapsed = clock.elapsed_since(start);
        assert!(elapsed.as_millis() < 100, "Should be very fast");
    }

    #[test]
    fn test_test_clock_deterministic() {
        let clock = TestClock::new(1000);
        assert_eq!(clock.now_millis(), 1000);

        clock.advance(500);
        assert_eq!(clock.now_millis(), 1500);

        clock.advance(200);
        assert_eq!(clock.now_millis(), 1700);
    }

    #[test]
    fn test_test_clock_set() {
        let clock = TestClock::new(0);
        clock.set(42000);
        assert_eq!(clock.now_millis(), 42000);
    }

    #[test]
    fn test_test_clock_elapsed_since() {
        let clock = TestClock::new(5000);
        let elapsed = clock.elapsed_since(3000);
        assert_eq!(elapsed, Duration::from_millis(2000));
    }

    #[test]
    fn test_test_clock_elapsed_future_returns_zero() {
        let clock = TestClock::new(1000);
        let elapsed = clock.elapsed_since(5000);
        assert_eq!(elapsed, Duration::ZERO);
    }
}
