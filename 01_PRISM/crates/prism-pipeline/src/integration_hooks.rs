//! Phase 11 — Integration Hooks (Prep Only).
//!
//! Trait definitions for future AIP and AI-QBFT integration.
//! These are interface-only — NOT implemented.

use prism_types::crypto::Hash256;

// ═══════════════════════════════════════════════════════════════════════════
// AIP Integration Hook
// ═══════════════════════════════════════════════════════════════════════════

/// Hook for attaching AIP (Agent Identity Protocol) identity to attestations.
///
/// When AIP is fully integrated, attestations will carry the agent's
/// verified identity chain, enabling:
/// - Identity-bound content provenance
/// - Cross-agent attestation delegation
/// - Reputation-weighted verification
///
/// **NOT IMPLEMENTED** — interface only.
pub trait AipIdentityBinder {
    /// Attach AIP identity to an attestation.
    /// Returns the attestation with identity metadata bound.
    fn bind_identity(
        &self,
        attestation_hash: &Hash256,
        agent_id: &[u8],
    ) -> Result<Vec<u8>, String>;

    /// Verify that an attestation's identity binding is valid.
    fn verify_identity_binding(
        &self,
        attestation_hash: &Hash256,
        binding: &[u8],
    ) -> Result<bool, String>;
}

// ═══════════════════════════════════════════════════════════════════════════
// AI-QBFT Integration Hook
// ═══════════════════════════════════════════════════════════════════════════

/// Hook for using AI-QBFT consensus for content verification.
///
/// When AI-QBFT is integrated, quorum verification will use the
/// full QBFT consensus protocol instead of local vote simulation:
/// - Network-distributed verification
/// - Byzantine fault tolerant consensus
/// - Round-based finality
///
/// **NOT IMPLEMENTED** — interface only.
pub trait QbftConsensusVerifier {
    /// Submit content for consensus verification via AI-QBFT.
    /// Returns a consensus certificate from the QBFT network.
    fn submit_for_consensus(
        &self,
        content_hash: &Hash256,
        entropy_features: &[u8],
    ) -> Result<Vec<u8>, String>;

    /// Verify a QBFT consensus certificate.
    fn verify_consensus_certificate(
        &self,
        certificate: &[u8],
    ) -> Result<bool, String>;
}
