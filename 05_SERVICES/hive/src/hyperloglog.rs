//! Approximate set cardinality estimator (HyperLogLog-inspired, simplified).
//!
//! Uses a 64-bucket estimator with FNV-1a hashing for approximate unique counting.
//! Error rate: ~10% for typical workloads (sufficient for swarm aggregate monitoring).

pub struct HyperLogLog {
    buckets: [u8; 64],
}

impl HyperLogLog {
    pub fn new() -> Self { Self { buckets: [0u8; 64] } }

    pub fn add(&mut self, item: &str) {
        let hash = fnv1a(item);
        let bucket = (hash & 0x3F) as usize; // lower 6 bits = bucket index
        let remainder = hash >> 6;
        let leading_zeros = remainder.leading_zeros() as u8 + 1;
        if leading_zeros > self.buckets[bucket] {
            self.buckets[bucket] = leading_zeros;
        }
    }

    /// Approximate cardinality estimate.
    pub fn estimate(&self) -> u64 {
        let m = 64.0f64;
        let alpha = 0.7213 / (1.0 + 1.079 / m);
        let sum: f64 = self.buckets.iter().map(|&b| 2.0f64.powi(-(b as i32))).sum();
        let raw = alpha * m * m / sum;
        raw.round() as u64
    }

    pub fn merge(&mut self, other: &HyperLogLog) {
        for (a, b) in self.buckets.iter_mut().zip(other.buckets.iter()) {
            if *b > *a { *a = *b; }
        }
    }
}

impl Default for HyperLogLog { fn default() -> Self { Self::new() } }

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(1099511628211); }
    h
}
