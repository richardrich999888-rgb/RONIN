//! Cascaded proof construction and verification.
//!
//! A `CascadedProof` binds a chain of `DelegationHop`s into a single
//! composite verification proof. The composite level is always the
//! minimum across all hops (weakest-link semantics).
//!
//! ## Verification Rules (Section 14.7)
//!
//! 1. `composite_level == min(hop.verification_level for all hops)`.
//! 2. Chain is contiguous: `chain[i].delegatee == chain[i+1].delegator`.
//! 3. No empty chains.
//! 4. `root_agent == chain[0].delegator`.
//! 5. `leaf_agent == chain[last].delegatee`.

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;
use vcp_types::identifiers::AgentId;
use vcp_types::verification_level::VerificationLevel;

use crate::hop::DelegationHop;

/// A cascaded verification proof over a delegation chain.
///
/// Binds a sequence of delegation hops into a single composite proof
/// with `composite_level = min(all hop levels)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CascadedProof {
    /// Content-derived proof identifier.
    cascade_id: [u8; 32],
    /// Ordered chain of delegation hops.
    chain: Vec<DelegationHop>,
    /// Composite verification level (min of all hops).
    composite_level: VerificationLevel,
    /// The root agent (original requester).
    root_agent: AgentId,
    /// The leaf agent (final executor).
    leaf_agent: AgentId,
    /// Root hash of the composite CMDAG.
    cmdag_root: [u8; 32],
    /// Total entropy consumed across all hops.
    total_entropy: u64,
}

impl CascadedProof {
    /// Builds a cascaded proof from a chain of delegation hops.
    ///
    /// # Arguments
    ///
    /// * `chain` — Ordered delegation hops (root → leaf direction).
    /// * `cmdag_root` — Root hash of the composite CMDAG.
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if the chain is empty.
    /// - `VCPError::CascadeChainBroken` if any hop's delegatee doesn't
    ///   match the next hop's delegator.
    pub fn build(
        chain: Vec<DelegationHop>,
        cmdag_root: [u8; 32],
    ) -> Result<Self, VCPError> {
        if chain.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "cascaded_proof_build",
            });
        }

        // Verify chain contiguity.
        for i in 0..chain.len() - 1 {
            if chain[i].delegatee() != chain[i + 1].delegator() {
                return Err(VCPError::CascadeChainBroken {
                    hop_index: i,
                    next_hop: i + 1,
                });
            }
        }

        // Compute composite level (min of all hops).
        let composite_level = chain
            .iter()
            .map(|h| h.verification_level())
            .min()
            .unwrap(); // Safe: chain is non-empty.

        let root_agent = *chain.first().unwrap().delegator();
        let leaf_agent = *chain.last().unwrap().delegatee();

        let total_entropy: u64 = chain
            .iter()
            .map(|h| h.entropy_consumed())
            .sum();

        // Compute cascade ID from chain content.
        let cascade_id = compute_cascade_id(&chain, &cmdag_root);

        Ok(Self {
            cascade_id,
            chain,
            composite_level,
            root_agent,
            leaf_agent,
            cmdag_root,
            total_entropy,
        })
    }

    /// Returns the cascade proof ID.
    pub fn cascade_id(&self) -> &[u8; 32] {
        &self.cascade_id
    }

    /// Returns the delegation chain.
    pub fn chain(&self) -> &[DelegationHop] {
        &self.chain
    }

    /// Returns the number of hops.
    pub fn chain_length(&self) -> usize {
        self.chain.len()
    }

    /// Returns the composite verification level.
    pub fn composite_level(&self) -> VerificationLevel {
        self.composite_level
    }

    /// Returns the root (originating) agent.
    pub fn root_agent(&self) -> &AgentId {
        &self.root_agent
    }

    /// Returns the leaf (executing) agent.
    pub fn leaf_agent(&self) -> &AgentId {
        &self.leaf_agent
    }

    /// Returns the composite CMDAG root hash.
    pub fn cmdag_root(&self) -> &[u8; 32] {
        &self.cmdag_root
    }

    /// Returns the total entropy consumed across all hops.
    pub fn total_entropy(&self) -> u64 {
        self.total_entropy
    }
}

impl core::fmt::Display for CascadedProof {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "CascadedProof(hops={}, level={}, entropy={})",
            self.chain.len(),
            self.composite_level.label(),
            self.total_entropy
        )
    }
}

/// Computes a content-addressed cascade ID from the chain.
fn compute_cascade_id(chain: &[DelegationHop], cmdag_root: &[u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-CASCADE/");
    for hop in chain {
        hasher.update(hop.delegator().as_bytes());
        hasher.update(hop.delegatee().as_bytes());
        hasher.update([hop.verification_level().as_u8()]);
        hasher.update(hop.proof_reference());
        hasher.update(hop.entropy_consumed().to_le_bytes());
    }
    hasher.update(cmdag_root);
    let result = hasher.finalize();
    let mut output = [0u8; 32];
    output.copy_from_slice(&result);
    output
}

/// Verifies a cascaded proof's structural integrity.
///
/// Checks:
/// 1. Chain is non-empty.
/// 2. Chain is contiguous.
/// 3. `composite_level == min(all hop levels)`.
/// 4. `cascade_id` matches recomputed value.
/// 5. `root_agent` and `leaf_agent` match chain endpoints.
///
/// # Returns
///
/// `Ok(true)` if the proof is structurally valid.
pub fn verify_cascade_structure(proof: &CascadedProof) -> Result<bool, VCPError> {
    // Check contiguity.
    for i in 0..proof.chain.len() - 1 {
        if proof.chain[i].delegatee() != proof.chain[i + 1].delegator() {
            return Ok(false);
        }
    }

    // Check composite level.
    let expected_level = proof
        .chain
        .iter()
        .map(|h| h.verification_level())
        .min()
        .unwrap();
    if proof.composite_level != expected_level {
        return Ok(false);
    }

    // Check root/leaf agents.
    if proof.root_agent() != proof.chain.first().unwrap().delegator() {
        return Ok(false);
    }
    if proof.leaf_agent() != proof.chain.last().unwrap().delegatee() {
        return Ok(false);
    }

    // Check cascade ID.
    let expected_id = compute_cascade_id(&proof.chain, &proof.cmdag_root);
    if proof.cascade_id != expected_id {
        return Ok(false);
    }

    // Check total entropy.
    let expected_entropy: u64 = proof.chain.iter().map(|h| h.entropy_consumed()).sum();
    if proof.total_entropy != expected_entropy {
        return Ok(false);
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_agent(n: u8) -> AgentId {
        let mut bytes = [0u8; 32];
        bytes[0] = n;
        bytes[31] = 1;
        AgentId::new(bytes).unwrap()
    }

    fn make_hop(from: u8, to: u8, level: VerificationLevel, entropy: u64) -> DelegationHop {
        DelegationHop::new(
            make_agent(from),
            make_agent(to),
            level,
            [from ^ to; 32],
            entropy,
        )
        .unwrap()
    }

    #[test]
    fn single_hop_cascade() {
        let chain = vec![make_hop(1, 2, VerificationLevel::TEEAttested, 100)];
        let proof = CascadedProof::build(chain, [0xAA; 32]).unwrap();
        assert_eq!(proof.chain_length(), 1);
        assert_eq!(proof.composite_level(), VerificationLevel::TEEAttested);
        assert_eq!(proof.root_agent(), &make_agent(1));
        assert_eq!(proof.leaf_agent(), &make_agent(2));
        assert_eq!(proof.total_entropy(), 100);
    }

    #[test]
    fn three_hop_cascade() {
        let chain = vec![
            make_hop(1, 2, VerificationLevel::FormallyProven, 100),
            make_hop(2, 3, VerificationLevel::CheckpointVerified, 200),
            make_hop(3, 4, VerificationLevel::TEEAttested, 150),
        ];
        let proof = CascadedProof::build(chain, [0xBB; 32]).unwrap();
        assert_eq!(proof.chain_length(), 3);
        // min(L5, L2, L4) = L2
        assert_eq!(proof.composite_level(), VerificationLevel::CheckpointVerified);
        assert_eq!(proof.root_agent(), &make_agent(1));
        assert_eq!(proof.leaf_agent(), &make_agent(4));
        assert_eq!(proof.total_entropy(), 450);
    }

    #[test]
    fn empty_chain_rejected() {
        assert!(CascadedProof::build(vec![], [0; 32]).is_err());
    }

    #[test]
    fn broken_chain_rejected() {
        let chain = vec![
            make_hop(1, 2, VerificationLevel::DVPVerified, 100),
            // Gap: hop 2 delegator is agent 3, but previous delegatee is agent 2
            make_hop(3, 4, VerificationLevel::DVPVerified, 100),
        ];
        let result = CascadedProof::build(chain, [0; 32]);
        assert!(result.is_err());
        match result.unwrap_err() {
            VCPError::CascadeChainBroken { hop_index, next_hop } => {
                assert_eq!(hop_index, 0);
                assert_eq!(next_hop, 1);
            }
            e => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn verify_structure_valid() {
        let chain = vec![
            make_hop(1, 2, VerificationLevel::TEEAttested, 100),
            make_hop(2, 3, VerificationLevel::DVPVerified, 200),
        ];
        let proof = CascadedProof::build(chain, [0xCC; 32]).unwrap();
        assert!(verify_cascade_structure(&proof).unwrap());
    }

    #[test]
    fn cascade_id_deterministic() {
        let chain1 = vec![
            make_hop(1, 2, VerificationLevel::CommitmentBound, 50),
            make_hop(2, 3, VerificationLevel::CheckpointVerified, 75),
        ];
        let chain2 = vec![
            make_hop(1, 2, VerificationLevel::CommitmentBound, 50),
            make_hop(2, 3, VerificationLevel::CheckpointVerified, 75),
        ];
        let p1 = CascadedProof::build(chain1, [0xDD; 32]).unwrap();
        let p2 = CascadedProof::build(chain2, [0xDD; 32]).unwrap();
        assert_eq!(p1.cascade_id(), p2.cascade_id());
    }

    #[test]
    fn cascade_id_changes_with_content() {
        let chain1 = vec![make_hop(1, 2, VerificationLevel::SelfReported, 10)];
        let chain2 = vec![make_hop(1, 2, VerificationLevel::CommitmentBound, 10)];
        let p1 = CascadedProof::build(chain1, [0; 32]).unwrap();
        let p2 = CascadedProof::build(chain2, [0; 32]).unwrap();
        assert_ne!(p1.cascade_id(), p2.cascade_id());
    }

    #[test]
    fn weakest_link_semantics() {
        // Even one L0 hop should bring the whole chain down to L0.
        let chain = vec![
            make_hop(1, 2, VerificationLevel::FormallyProven, 100),
            make_hop(2, 3, VerificationLevel::FormallyProven, 100),
            make_hop(3, 4, VerificationLevel::SelfReported, 100),
            make_hop(4, 5, VerificationLevel::FormallyProven, 100),
        ];
        let proof = CascadedProof::build(chain, [0; 32]).unwrap();
        assert_eq!(proof.composite_level(), VerificationLevel::SelfReported);
    }

    #[test]
    fn display_format() {
        let chain = vec![make_hop(1, 2, VerificationLevel::DVPVerified, 42)];
        let proof = CascadedProof::build(chain, [0; 32]).unwrap();
        let s = format!("{proof}");
        assert!(s.contains("hops=1"));
        assert!(s.contains("DVPVerified"));
        assert!(s.contains("42"));
    }

    #[test]
    fn long_chain_five_hops() {
        let chain = vec![
            make_hop(1, 2, VerificationLevel::FormallyProven, 10),
            make_hop(2, 3, VerificationLevel::TEEAttested, 20),
            make_hop(3, 4, VerificationLevel::DVPVerified, 30),
            make_hop(4, 5, VerificationLevel::CheckpointVerified, 40),
            make_hop(5, 6, VerificationLevel::CommitmentBound, 50),
        ];
        let proof = CascadedProof::build(chain, [0xFF; 32]).unwrap();
        assert_eq!(proof.chain_length(), 5);
        assert_eq!(proof.composite_level(), VerificationLevel::CommitmentBound);
        assert_eq!(proof.total_entropy(), 150);
        assert_eq!(proof.root_agent(), &make_agent(1));
        assert_eq!(proof.leaf_agent(), &make_agent(6));
    }
}
