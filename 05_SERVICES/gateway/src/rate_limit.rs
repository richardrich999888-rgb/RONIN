//! In-memory token-bucket rate limiter — 100 requests/minute per API key.
//!
//! Algorithm: token bucket with continuous refill.
//!   - Capacity:      `capacity` tokens (default 100)
//!   - Refill rate:   `capacity / 60` tokens per second
//!   - Each request:  consumes 1 token
//!   - On arrival:    refill tokens proportional to elapsed seconds, then consume
//!
//! Bucket state is protected by a `std::sync::Mutex` (not tokio) because the
//! critical section is pure arithmetic — no await points, so blocking is fine.

use std::{collections::HashMap, sync::Mutex, time::Instant};

struct Bucket {
    tokens: f64,
    last_refill: Instant,
}

pub struct RateLimiter {
    buckets: Mutex<HashMap<String, Bucket>>,
    /// Tokens added per second (= capacity / 60 for per-minute limits).
    rate_per_sec: f64,
    /// Maximum tokens a bucket can hold.
    capacity: f64,
}

impl RateLimiter {
    /// Create a limiter allowing `requests_per_minute` per key.
    pub fn new(requests_per_minute: f64) -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
            rate_per_sec: requests_per_minute / 60.0,
            capacity: requests_per_minute,
        }
    }

    /// Check if `key` may proceed.
    /// Returns `true` (allowed) or `false` (rate-limited).
    pub fn check(&self, key: &str) -> bool {
        let mut map = self.buckets.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();

        let bucket = map.entry(key.to_owned()).or_insert_with(|| Bucket {
            tokens: self.capacity, // new keys start with a full bucket
            last_refill: now,
        });

        // Refill tokens proportional to elapsed time since last check.
        let elapsed_secs = now.duration_since(bucket.last_refill).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed_secs * self.rate_per_sec).min(self.capacity);
        bucket.last_refill = now;

        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── Test 1: first request is always allowed ────────────────────────────────

    #[test]
    fn test_first_request_allowed() {
        let rl = RateLimiter::new(100.0);
        assert!(rl.check("key-a"), "first request must be allowed");
    }

    // ── Test 2: burst of exactly capacity is allowed; capacity+1 is rejected ──

    #[test]
    fn test_burst_capacity() {
        let capacity = 10.0_f64;
        let rl = RateLimiter::new(capacity);

        for i in 0..10 {
            assert!(
                rl.check("burst-key"),
                "request {i} must be allowed within burst"
            );
        }
        // 11th request should be rate-limited (bucket empty)
        assert!(!rl.check("burst-key"), "request 11 must be rate-limited");
    }

    // ── Test 3: separate API keys have independent buckets ────────────────────

    #[test]
    fn test_independent_buckets() {
        let rl = RateLimiter::new(2.0);

        assert!(rl.check("key-x"));
        assert!(rl.check("key-x"));
        assert!(!rl.check("key-x"), "key-x must be exhausted");

        // key-y has its own bucket — unaffected
        assert!(rl.check("key-y"), "key-y must still be allowed");
    }
}
