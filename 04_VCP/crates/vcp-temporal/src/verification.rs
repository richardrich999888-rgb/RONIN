//! End-to-end temporal anchor verification.
//!
//! Combines chain integrity, TSA consensus, temporal ordering, and
//! freshness checks into a single verification result.

use vcp_types::errors::VCPError;

use crate::anchor_chain::{
    verify_chain_integrity, verify_min_tsa_count, verify_temporal_ordering,
    verify_tsa_consensus, TemporalAnchorChain,
};
use crate::decay::{check_freshness, compute_trust, DecayConfig};
use vcp_types::verification_level::VerificationLevel;

/// Configuration for temporal anchor verification.
#[derive(Debug, Clone)]
pub struct TemporalVerificationConfig {
    /// Minimum number of TSA timestamps per anchor.
    pub min_tsa_count: usize,
    /// Maximum allowed TSA timestamp spread in milliseconds.
    pub max_tsa_divergence_ms: u64,
}

/// Result of temporal anchor verification.
#[derive(Debug, Clone)]
pub struct TemporalVerification {
    /// Whether the chain integrity is valid.
    pub chain_integrity: bool,
    /// Whether temporal ordering is maintained.
    pub temporal_ordering: bool,
    /// Whether TSA consensus is within tolerance.
    pub tsa_consensus: bool,
    /// Whether minimum TSA count is satisfied.
    pub tsa_count_sufficient: bool,
    /// Chain length.
    pub chain_length: usize,
    /// Overall pass/fail.
    pub valid: bool,
}

/// Performs end-to-end temporal anchor verification.
///
/// Checks:
/// 1. Hash chain integrity (anchor IDs, linking, sequence numbers).
/// 2. Temporal ordering (median timestamps non-decreasing).
/// 3. TSA consensus (timestamp spread within tolerance).
/// 4. Minimum TSA count per anchor.
///
/// # Arguments
///
/// * `chain` — The temporal anchor chain to verify.
/// * `config` — Verification configuration.
///
/// # Returns
///
/// A `TemporalVerification` with detailed pass/fail per check.
pub fn verify_temporal_anchors(
    chain: &TemporalAnchorChain,
    config: &TemporalVerificationConfig,
) -> Result<TemporalVerification, VCPError> {
    let chain_integrity = verify_chain_integrity(chain)?;
    let temporal_ordering = verify_temporal_ordering(chain)?;

    let tsa_consensus = verify_tsa_consensus(chain, config.max_tsa_divergence_ms)
        .unwrap_or_default();

    let tsa_count_sufficient = verify_min_tsa_count(chain, config.min_tsa_count)
        .unwrap_or_default();

    let valid = chain_integrity && temporal_ordering && tsa_consensus && tsa_count_sufficient;

    Ok(TemporalVerification {
        chain_integrity,
        temporal_ordering,
        tsa_consensus,
        tsa_count_sufficient,
        chain_length: chain.len(),
        valid,
    })
}

/// Computes the effective trust of a proof at `now_seconds`.
///
/// Combines verification level base trust with temporal decay.
///
/// # Arguments
///
/// * `level` — Verification level of the proof.
/// * `issued_at_seconds` — When the proof was issued.
/// * `now_seconds` — Current time.
/// * `decay_config` — Decay function configuration.
///
/// # Returns
///
/// The effective trust in `[0.0, 1.0]`, or `Err` if the proof has expired.
pub fn effective_trust(
    level: VerificationLevel,
    issued_at_seconds: u64,
    now_seconds: u64,
    decay_config: &DecayConfig,
) -> Result<f64, VCPError> {
    let elapsed = now_seconds.saturating_sub(issued_at_seconds);
    check_freshness(issued_at_seconds, now_seconds, decay_config.validity_seconds)?;
    compute_trust(level, decay_config, elapsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anchor_chain::TemporalAnchorChain;
    use crate::decay::DecayConfig;

    fn make_valid_chain() -> TemporalAnchorChain {
        let mut chain =
            TemporalAnchorChain::new_genesis([0xAA; 32], vec![1000, 1005, 1010]).unwrap();
        chain.append([0xBB; 32], vec![2000, 2005, 2010]).unwrap();
        chain.append([0xCC; 32], vec![3000, 3005, 3010]).unwrap();
        chain
    }

    #[test]
    fn verify_valid_chain() {
        let chain = make_valid_chain();
        let config = TemporalVerificationConfig {
            min_tsa_count: 3,
            max_tsa_divergence_ms: 50,
        };
        let result = verify_temporal_anchors(&chain, &config).unwrap();
        assert!(result.chain_integrity);
        assert!(result.temporal_ordering);
        assert!(result.tsa_consensus);
        assert!(result.tsa_count_sufficient);
        assert!(result.valid);
        assert_eq!(result.chain_length, 3);
    }

    #[test]
    fn verify_insufficient_tsa_count() {
        let chain = TemporalAnchorChain::new_genesis([1; 32], vec![100]).unwrap();
        let config = TemporalVerificationConfig {
            min_tsa_count: 3,
            max_tsa_divergence_ms: 100,
        };
        let result = verify_temporal_anchors(&chain, &config).unwrap();
        assert!(result.chain_integrity);
        assert!(!result.tsa_count_sufficient);
        assert!(!result.valid);
    }

    #[test]
    fn verify_tsa_divergence_exceeded() {
        let chain = TemporalAnchorChain::new_genesis(
            [1; 32],
            vec![1000, 2000, 3000], // Spread = 2000ms
        )
        .unwrap();
        let config = TemporalVerificationConfig {
            min_tsa_count: 1,
            max_tsa_divergence_ms: 100,
        };
        let result = verify_temporal_anchors(&chain, &config).unwrap();
        assert!(!result.tsa_consensus);
        assert!(!result.valid);
    }

    #[test]
    fn effective_trust_fresh_proof() {
        let config = DecayConfig::step(3600);
        let trust = effective_trust(
            VerificationLevel::TEEAttested,
            1000,
            1500,
            &config,
        )
        .unwrap();
        // L4 base_trust = 0.9, step decay within validity = 1.0
        assert!((trust - 0.9).abs() < 1e-10);
    }

    #[test]
    fn effective_trust_expired_proof() {
        let config = DecayConfig::step(3600);
        let result = effective_trust(
            VerificationLevel::TEEAttested,
            1000,
            5000,
            &config,
        );
        assert!(result.is_err());
    }

    #[test]
    fn effective_trust_linear_decay() {
        let config = DecayConfig::linear(1000);
        // L3 base_trust = 0.75, elapsed = 500, decay = 0.5
        let trust = effective_trust(
            VerificationLevel::DVPVerified,
            0,
            500,
            &config,
        )
        .unwrap();
        assert!((trust - 0.375).abs() < 1e-10);
    }

    #[test]
    fn verify_all_checks_on_single_anchor() {
        let chain = TemporalAnchorChain::new_genesis(
            [0xFF; 32],
            vec![100, 102, 104],
        )
        .unwrap();
        let config = TemporalVerificationConfig {
            min_tsa_count: 1,
            max_tsa_divergence_ms: 10,
        };
        let result = verify_temporal_anchors(&chain, &config).unwrap();
        assert!(result.valid);
    }
}
