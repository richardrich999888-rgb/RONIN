//! Verifier-specific error types.

use vcp_types::verification_level::VerificationLevel;

/// Errors from the verification orchestrator.
#[derive(Debug, thiserror::Error)]
pub enum VerifierError {
    /// Level negotiation failed: provider cannot meet minimum requirements.
    #[error("Negotiation failed: effective minimum {effective_min:?} > provider max {provider_max:?}")]
    NegotiationFailed {
        /// The effective minimum level required.
        effective_min: VerificationLevel,
        /// The maximum level the provider can achieve.
        provider_max: VerificationLevel,
    },

    /// Required proof data is missing for the requested level.
    #[error("Missing proof data for {level:?}: {what}")]
    MissingProofData {
        /// The level being verified.
        level: VerificationLevel,
        /// Description of what's missing.
        what: String,
    },

    /// A sub-verification mechanism failed.
    #[error("Verification mechanism failed: {0}")]
    MechanismFailed(String),
}
