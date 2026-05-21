//! Shannon Verification Channel Theory (SVCT).
//!
//! Applies information theory to compute minimum proof sizes and
//! maximum verification throughput. These bounds ensure that verification
//! protocols cannot be cheated by compression or channel tricks.

use crate::errors::PhysicsError;

/// Compute minimum verification proof size in bits.
///
/// `L_proof >= ⌈log₂(1/p_fa)⌉ + ⌈log₂(1/p_fr)⌉`
///
/// Where `p_fa` is the false acceptance probability and `p_fr` is the
/// false rejection probability. This is the minimum number of bits
/// needed to distinguish genuine proofs from forgeries with the
/// specified error probabilities.
///
/// # Errors
///
/// Returns `Err(InvalidProbability)` if either probability is <= 0 or > 1.
pub fn compute_min_proof_size(
    false_accept_prob: f64,
    false_reject_prob: f64,
) -> Result<u64, PhysicsError> {
    if false_accept_prob <= 0.0 || false_accept_prob > 1.0 {
        return Err(PhysicsError::InvalidProbability(false_accept_prob));
    }
    if false_reject_prob <= 0.0 || false_reject_prob > 1.0 {
        return Err(PhysicsError::InvalidProbability(false_reject_prob));
    }

    let bits_fa = (1.0 / false_accept_prob).log2().ceil() as u64;
    let bits_fr = (1.0 / false_reject_prob).log2().ceil() as u64;

    Ok(bits_fa + bits_fr)
}

/// Compute maximum verification throughput (proofs/second) for a channel.
///
/// `throughput = channel_bps / proof_size_bits`
///
/// This is the maximum number of proofs that can be verified per second
/// given a channel with the specified bandwidth and minimum proof size.
///
/// # Errors
///
/// Returns `Err(InvalidProbability)` if `proof_size_bits` is 0 (would be
/// division by zero, and a 0-bit proof has no security).
pub fn compute_verification_throughput(
    channel_bps: u64,
    proof_size_bits: u64,
) -> Result<f64, PhysicsError> {
    if proof_size_bits == 0 {
        return Err(PhysicsError::InvalidProbability(0.0));
    }
    Ok(channel_bps as f64 / proof_size_bits as f64)
}

/// Compute the Shannon channel capacity for a given bandwidth and SNR.
///
/// `C = B × log₂(1 + SNR)` bits/second
///
/// Where B is bandwidth in Hz and SNR is the signal-to-noise ratio.
pub fn compute_channel_capacity(bandwidth_hz: f64, snr: f64) -> Result<f64, PhysicsError> {
    if bandwidth_hz < 0.0 {
        return Err(PhysicsError::NegativeEnergy(bandwidth_hz)); // reuse error type
    }
    if snr < 0.0 {
        return Err(PhysicsError::NegativeEnergy(snr));
    }
    Ok(bandwidth_hz * (1.0 + snr).log2())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_proof_size_128bit_security() {
        // p_fa = p_fr = 2^-128 → ⌈128⌉ + ⌈128⌉ = 256 bits
        let p = 2.0_f64.powi(-128);
        let size = compute_min_proof_size(p, p).unwrap();
        assert_eq!(size, 256);
    }

    #[test]
    fn min_proof_size_256bit_security() {
        // p_fa = p_fr = 2^-256 → 512 bits
        let p = 2.0_f64.powi(-256);
        let size = compute_min_proof_size(p, p).unwrap();
        assert_eq!(size, 512);
    }

    #[test]
    fn min_proof_size_p_fa_zero() {
        let result = compute_min_proof_size(0.0, 0.5);
        assert!(matches!(result, Err(PhysicsError::InvalidProbability(_))));
    }

    #[test]
    fn min_proof_size_p_fa_negative() {
        let result = compute_min_proof_size(-0.1, 0.5);
        assert!(matches!(result, Err(PhysicsError::InvalidProbability(_))));
    }

    #[test]
    fn min_proof_size_p_fa_greater_than_one() {
        let result = compute_min_proof_size(1.5, 0.5);
        assert!(matches!(result, Err(PhysicsError::InvalidProbability(_))));
    }

    #[test]
    fn min_proof_size_p_fa_one() {
        // p_fa = 1.0 → ⌈log₂(1)⌉ = 0 bits (no security needed for acceptance)
        let size = compute_min_proof_size(1.0, 1.0).unwrap();
        assert_eq!(size, 0);
    }

    #[test]
    fn min_proof_size_asymmetric() {
        // p_fa = 2^-128, p_fr = 2^-64 → 128 + 64 = 192 bits
        let p_fa = 2.0_f64.powi(-128);
        let p_fr = 2.0_f64.powi(-64);
        let size = compute_min_proof_size(p_fa, p_fr).unwrap();
        assert_eq!(size, 192);
    }

    #[test]
    fn throughput_1gbps_256bit_proofs() {
        // 1 Gbps = 10^9 bps, 256-bit proofs
        // Throughput = 10^9 / 256 ≈ 3,906,250 proofs/s
        let tp = compute_verification_throughput(1_000_000_000, 256).unwrap();
        assert!((tp - 3_906_250.0).abs() < 1.0);
    }

    #[test]
    fn throughput_zero_channel() {
        let tp = compute_verification_throughput(0, 256).unwrap();
        assert_eq!(tp, 0.0);
    }

    #[test]
    fn throughput_zero_proof_size() {
        let result = compute_verification_throughput(1_000_000_000, 0);
        assert!(matches!(result, Err(PhysicsError::InvalidProbability(_))));
    }

    #[test]
    fn channel_capacity_basic() {
        // 1 MHz bandwidth, SNR = 1000 (30 dB)
        // C = 10^6 × log₂(1001) ≈ 9.97 × 10^6 bps
        let c = compute_channel_capacity(1e6, 1000.0).unwrap();
        assert!(c > 9e6);
        assert!(c < 10.5e6);
    }

    #[test]
    fn channel_capacity_zero_snr() {
        // SNR = 0 → log₂(1) = 0 → capacity = 0
        let c = compute_channel_capacity(1e6, 0.0).unwrap();
        assert_eq!(c, 0.0);
    }

    #[test]
    fn min_proof_size_monotonic() {
        // Lower probability (higher security) → more bits
        let s1 = compute_min_proof_size(0.1, 0.1).unwrap();
        let s2 = compute_min_proof_size(0.01, 0.01).unwrap();
        let s3 = compute_min_proof_size(0.001, 0.001).unwrap();
        assert!(s1 <= s2);
        assert!(s2 <= s3);
    }
}
