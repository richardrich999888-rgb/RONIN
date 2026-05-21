//! Configuration types for PRISM.
//!
//! Contains all tunable parameters for the four PRISM mechanisms.
//! Default values documented per the build specification.

use core::time::Duration;

/// Master configuration for a PRISM node.
///
/// Encapsulates parameters for MPCV, EACD, CAPE, and AMIS mechanisms.
#[derive(Clone, Debug, PartialEq)]
pub struct PrismConfig {
    // ═══════ MPCV parameters ═══════
    /// Total number of verifier nodes in the network
    pub verifier_count: usize,
    /// Maximum number of Byzantine (faulty) verifiers: f
    pub max_byzantine_verifiers: usize,
    /// Quorum threshold for attestation validity: 2f+1
    pub quorum_threshold: usize,
    /// Size of VRF-selected committee per verification round
    pub committee_size: usize,

    // ═══════ EACD parameters ═══════
    /// AES score above this threshold = Natural classification (default: 0.7)
    pub aes_natural_threshold: f64,
    /// AES score below this threshold = AiGenerated classification (default: 0.3)
    pub aes_ai_threshold: f64,
    /// Tolerance for CPC entropy profile verification (default: 0.05)
    pub entropy_tolerance: f64,

    // ═══════ CAPE parameters ═══════
    /// Maximum Hamming distance for perceptual hash match (default: 10)
    pub phash_threshold: u32,
    /// Current CPC format version
    pub cpc_version: u32,

    // ═══════ AMIS parameters ═══════
    /// Maximum fine-tuning chain length in model lineage (default: 100)
    pub max_lineage_depth: u32,
    /// How long an authorization is valid (default: 365 days)
    pub authorization_expiry: Duration,

    // ═══════ Crypto parameters ═══════
    /// Dilithium security level: 3 = NIST Level 3 (ML-DSA-65)
    pub dilithium_security_level: u8,
}

impl Default for PrismConfig {
    fn default() -> Self {
        let f = 1; // default: tolerate 1 Byzantine verifier
        Self {
            // MPCV: 4 verifiers, f=1, quorum=3
            verifier_count: 4,
            max_byzantine_verifiers: f,
            quorum_threshold: 2 * f + 1, // 3
            committee_size: 4,

            // EACD: classification thresholds
            aes_natural_threshold: 0.7,
            aes_ai_threshold: 0.3,
            entropy_tolerance: 0.05,

            // CAPE: perceptual hash tolerance
            phash_threshold: 10,
            cpc_version: 1,

            // AMIS: lineage and authorization
            max_lineage_depth: 100,
            authorization_expiry: Duration::from_secs(365 * 24 * 60 * 60),

            // Crypto: Dilithium-3
            dilithium_security_level: 3,
        }
    }
}

impl PrismConfig {
    /// Computes the quorum threshold for given verifier count and Byzantine tolerance.
    ///
    /// Uses the formula: 2f + 1, where f = max_byzantine_verifiers.
    /// For n = 3f + 1, this equals the classic BFT quorum.
    pub fn compute_quorum(n: usize, f: usize) -> usize {
        assert!(
            n > 2 * f,
            "verifier_count must be > 2f for BFT safety (n={}, f={})",
            n,
            f
        );
        2 * f + 1
    }

    /// Validates the configuration for internal consistency.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.verifier_count <= 2 * self.max_byzantine_verifiers {
            return Err(ConfigError::InsufficientVerifiers {
                n: self.verifier_count,
                f: self.max_byzantine_verifiers,
            });
        }
        if self.quorum_threshold != 2 * self.max_byzantine_verifiers + 1 {
            return Err(ConfigError::InvalidQuorum {
                expected: 2 * self.max_byzantine_verifiers + 1,
                actual: self.quorum_threshold,
            });
        }
        if self.aes_natural_threshold <= self.aes_ai_threshold {
            return Err(ConfigError::InvalidThresholds {
                natural: self.aes_natural_threshold,
                ai: self.aes_ai_threshold,
            });
        }
        if self.dilithium_security_level != 3 {
            return Err(ConfigError::UnsupportedSecurityLevel(
                self.dilithium_security_level,
            ));
        }
        Ok(())
    }
}

/// Configuration validation errors.
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigError {
    /// n must be > 2f for BFT safety
    InsufficientVerifiers { n: usize, f: usize },
    /// Quorum must equal 2f+1
    InvalidQuorum { expected: usize, actual: usize },
    /// Natural threshold must be > AI threshold
    InvalidThresholds { natural: f64, ai: f64 },
    /// Only Dilithium-3 (level 3) is supported
    UnsupportedSecurityLevel(u8),
}
