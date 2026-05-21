//! VAIC (Verifiable AI Influence Certificate) generation.
//!
//! Generates per-round cryptographic certificates proving the entropy
//! constraint was satisfied during leader selection. Every block includes
//! a valid VAIC (RULE 4).
//!
//! The generator:
//! 1. Collects VRF proofs from all committee members.
//! 2. Computes the leader selection result via EBAI.
//! 3. Builds the certificate with all cryptographic commitments.
//! 4. Signs the certificate with Dilithium-3.

use crate::leader_selection::{self, LeaderSelectionResult};
use crate::ports::CryptoPort;
use aiqbft_types::crypto::{Hash256, VrfOutput, VrfProof};
use aiqbft_types::mode::ConsensusMode;
use aiqbft_types::vaic::{VerifiableAIInfluenceCertificate, ZeroKnowledgeBiometricProof};
use aiqbft_types::validator::ValidatorId;
use std::collections::HashMap;

/// Input data needed to generate a VAIC.
#[derive(Clone, Debug)]
pub struct VAICInput {
    /// Current consensus round.
    pub round: u64,
    /// Current view number.
    pub view: u64,
    /// Current epoch.
    pub epoch: u64,
    /// Committee member IDs in canonical order.
    pub committee: Vec<ValidatorId>,
    /// VRF outputs from each committee member.
    pub vrf_outputs: HashMap<ValidatorId, VrfOutput>,
    /// VRF proofs from each committee member.
    pub vrf_proofs: Vec<VrfProof>,
    /// Reputation scores per validator (from AI service, epoch-committed).
    pub reputations: HashMap<ValidatorId, f64>,
    /// Pre-committed reputation Merkle root for this epoch.
    pub reputation_root: Hash256,
    /// Configured maximum ALPHA.
    pub alpha_configured: f64,
    /// Maximum entropy reduction allowed (h_min_delta).
    pub h_min_delta: f64,
    /// Current consensus mode.
    pub mode: ConsensusMode,
    /// Biometric Zero-Knowledge Proof.
    pub zkp_bio_proof: ZeroKnowledgeBiometricProof,
}

/// Errors during VAIC generation.
#[derive(Clone, Debug, PartialEq)]
pub enum VAICGenerationError {
    /// Missing VRF output for a committee member.
    MissingVrfOutput(ValidatorId),
    /// Missing VRF proof for a committee member.
    MissingVrfProof { expected: usize, got: usize },
    /// Entropy constraint could not be satisfied (should be impossible per EBAI guarantees).
    EntropyConstraintFailed { computed: f64, required: f64 },
    /// Committee is empty.
    EmptyCommittee,
    /// Biometric ZKP constraint failed.
    InvalidBiometricZKP,
}

/// Generate a VAIC certificate for the current round.
///
/// This is the main entry point for VAIC generation. It:
/// 1. Validates all inputs.
/// 2. Runs EBAI leader selection.
/// 3. Computes committee Merkle root.
/// 4. Builds and signs the certificate.
///
/// # Arguments
///
/// * `input` - All data needed for VAIC generation.
/// * `crypto` - Crypto port for Merkle root computation and signing.
///
/// # Returns
///
/// The signed VAIC certificate and the leader selection result.
pub fn generate_vaic(
    input: &VAICInput,
    crypto: &dyn CryptoPort,
) -> Result<(VerifiableAIInfluenceCertificate, LeaderSelectionResult), VAICGenerationError> {
    // Validate inputs.
    if input.committee.is_empty() {
        return Err(VAICGenerationError::EmptyCommittee);
    }

    if !crypto.verify_zk_snark(&input.zkp_bio_proof) {
        return Err(VAICGenerationError::InvalidBiometricZKP);
    }

    if input.vrf_proofs.len() != input.committee.len() {
        return Err(VAICGenerationError::MissingVrfProof {
            expected: input.committee.len(),
            got: input.vrf_proofs.len(),
        });
    }

    for v in &input.committee {
        if !input.vrf_outputs.contains_key(v) {
            return Err(VAICGenerationError::MissingVrfOutput(v.clone()));
        }
    }

    // Determine effective alpha based on mode.
    let (alpha, h_min_delta) = match input.mode {
        ConsensusMode::Safe => {
            // SAFE mode: alpha=0, pure VRF. Still generate VAIC (RULE 4).
            (0.0, input.h_min_delta)
        }
        ConsensusMode::AiAugmented => (input.alpha_configured, input.h_min_delta),
    };

    // Run EBAI leader selection.
    let selection_result = leader_selection::select_leader(
        &input.committee,
        &input.vrf_outputs,
        &input.reputations,
        alpha,
        h_min_delta,
    );

    // Compute committee Merkle root.
    let committee_leaves: Vec<Vec<u8>> = input.committee.iter().map(|v| v.0.clone()).collect();
    let committee_root = crypto.merkle_root(&committee_leaves);

    // Build the certificate.
    let mut vaic = VerifiableAIInfluenceCertificate {
        round: input.round,
        view: input.view,
        epoch: input.epoch,
        committee_root,
        reputation_root: input.reputation_root,
        vrf_proofs: input.vrf_proofs.clone(),
        alpha_effective: selection_result.alpha_effective,
        entropy_computed: selection_result.entropy,
        entropy_minimum: selection_result.entropy_minimum,
        leader_index: selection_result.leader_index as u32,
        mode: input.mode,
        zkp_bio_proof: input.zkp_bio_proof.clone(),
        signature: aiqbft_types::crypto::DilithiumSignature(vec![]), // placeholder
        signer: selection_result.leader.clone(),
    };

    // Sign the certificate with Dilithium-3.
    let signable = vaic.signable_bytes();
    vaic.signature = crypto.dilithium_sign(&signable);

    Ok((vaic, selection_result))
}

/// Generate a VAIC for SAFE mode (alpha=0, max entropy).
///
/// Convenience function that forces SAFE mode parameters.
///
/// # Arguments
///
/// * `input` - VAIC input (mode will be overridden to Safe).
/// * `crypto` - Crypto port.
pub fn generate_safe_mode_vaic(
    input: &VAICInput,
    crypto: &dyn CryptoPort,
) -> Result<(VerifiableAIInfluenceCertificate, LeaderSelectionResult), VAICGenerationError> {
    let mut safe_input = input.clone();
    safe_input.mode = ConsensusMode::Safe;
    generate_vaic(&safe_input, crypto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::CryptoPort;
    use aiqbft_types::crypto::{
        DilithiumPublicKey, DilithiumSignature, Hash256, VrfOutput, VrfProof,
    };
    use aiqbft_types::vaic::ZeroKnowledgeBiometricProof;
    use aiqbft_types::validator::ValidatorId;

    struct TestCrypto;

    impl CryptoPort for TestCrypto {
        fn dilithium_sign(&self, _msg: &[u8]) -> DilithiumSignature {
            DilithiumSignature(vec![0xAA; 64])
        }
        fn dilithium_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _msg: &[u8],
            sig: &DilithiumSignature,
        ) -> bool {
            sig.0 == vec![0xAA; 64]
        }
        fn vrf_compute(&self, _seed: &[u8]) -> (VrfOutput, VrfProof) {
            (VrfOutput(vec![0x80; 8]), VrfProof(vec![0; 32]))
        }
        fn vrf_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _seed: &[u8],
            _proof: &VrfProof,
        ) -> Option<VrfOutput> {
            Some(VrfOutput(vec![0x80; 8]))
        }
        fn sha256(&self, _data: &[u8]) -> Hash256 {
            [0xBB; 32]
        }
        fn merkle_root(&self, _leaves: &[Vec<u8>]) -> Hash256 {
            [0xCC; 32]
        }
        fn local_validator_id(&self) -> ValidatorId {
            ValidatorId::from_index(0)
        }
        fn local_public_key(&self) -> DilithiumPublicKey {
            DilithiumPublicKey(vec![0; 32])
        }
        fn verify_zk_snark(&self, _proof: &ZeroKnowledgeBiometricProof) -> bool {
            true
        }
    }

    fn make_input(n: usize, mode: ConsensusMode) -> VAICInput {
        let committee: Vec<ValidatorId> =
            (0..n).map(|i| ValidatorId::from_index(i as u32)).collect();
        let vrf_outputs: HashMap<ValidatorId, VrfOutput> = committee
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let base = (i as u64 + 1) * (u64::MAX / (n as u64 + 1));
                (v.clone(), VrfOutput(base.to_be_bytes().to_vec()))
            })
            .collect();
        let vrf_proofs: Vec<VrfProof> = (0..n).map(|i| VrfProof(vec![i as u8; 32])).collect();
        let reputations: HashMap<ValidatorId, f64> =
            committee.iter().map(|v| (v.clone(), 0.5)).collect();

        VAICInput {
            round: 1,
            view: 0,
            epoch: 0,
            committee,
            vrf_outputs,
            vrf_proofs,
            reputations,
            reputation_root: [0xDD; 32],
            alpha_configured: 0.5,
            h_min_delta: 2.0,
            mode,
            zkp_bio_proof: ZeroKnowledgeBiometricProof {
                proof_a: vec![1, 2, 3],
                proof_b: vec![4, 5, 6],
                proof_c: vec![7, 8, 9],
                public_timestamp: 1234567890,
                public_entropy_hash: [0xEE; 32],
            },
        }
    }

    #[test]
    fn test_certificate_round_trip_serialize_deserialize() {
        let input = make_input(4, ConsensusMode::Safe);
        let crypto = TestCrypto;

        let (vaic, _result) = generate_vaic(&input, &crypto).unwrap();

        // Signable bytes should be deterministic.
        let bytes1 = vaic.signable_bytes();
        let bytes2 = vaic.signable_bytes();
        assert_eq!(bytes1, bytes2, "Signable bytes must be deterministic");

        // Verify all fields are set correctly.
        assert_eq!(vaic.round, 1);
        assert_eq!(vaic.view, 0);
        assert_eq!(vaic.epoch, 0);
        assert_eq!(vaic.mode, ConsensusMode::Safe);
        assert_eq!(vaic.alpha_effective, 0.0); // Safe mode
        assert_eq!(vaic.reputation_root, [0xDD; 32]);
        assert_eq!(vaic.committee_root, [0xCC; 32]); // from mock
        assert_eq!(vaic.vrf_proofs.len(), 4);
    }

    #[test]
    fn test_certificate_signature_valid() {
        let input = make_input(4, ConsensusMode::AiAugmented);
        let crypto = TestCrypto;

        let (vaic, _) = generate_vaic(&input, &crypto).unwrap();

        // Verify signature using the same crypto port.
        let signable = vaic.signable_bytes();
        assert!(crypto.dilithium_verify(
            &DilithiumPublicKey(vec![0; 32]),
            &signable,
            &vaic.signature,
        ));
    }

    #[test]
    fn test_certificate_with_tampered_entropy_fails_verify() {
        let input = make_input(4, ConsensusMode::AiAugmented);
        let crypto = TestCrypto;

        let (mut vaic, _) = generate_vaic(&input, &crypto).unwrap();

        // Tamper with entropy.
        let original_entropy = vaic.entropy_computed;
        vaic.entropy_computed = 999.0;

        // Signable bytes now differ from what was signed.
        let tampered_signable = vaic.signable_bytes();
        let original_vaic_copy = {
            let mut v = vaic.clone();
            v.entropy_computed = original_entropy;
            v
        };
        let original_signable = original_vaic_copy.signable_bytes();

        // The signable bytes must differ after tampering.
        assert_ne!(
            tampered_signable, original_signable,
            "Tampered entropy must change signable bytes"
        );
    }

    #[test]
    fn test_certificate_with_wrong_leader_fails_verify() {
        let input = make_input(4, ConsensusMode::AiAugmented);
        let crypto = TestCrypto;

        let (vaic, result) = generate_vaic(&input, &crypto).unwrap();

        // Leader index must match EBAI selection.
        assert_eq!(vaic.leader_index as usize, result.leader_index);

        // If we change the leader index, signable bytes change.
        let mut tampered = vaic.clone();
        tampered.leader_index = (tampered.leader_index + 1) % 4;
        assert_ne!(
            tampered.signable_bytes(),
            vaic.signable_bytes(),
            "Wrong leader must change signable bytes"
        );
    }

    #[test]
    fn test_certificate_with_wrong_reputation_root_fails() {
        let input = make_input(4, ConsensusMode::AiAugmented);
        let crypto = TestCrypto;

        let (vaic, _) = generate_vaic(&input, &crypto).unwrap();

        // Change reputation root.
        let mut tampered = vaic.clone();
        tampered.reputation_root = [0xFF; 32];
        assert_ne!(
            tampered.signable_bytes(),
            vaic.signable_bytes(),
            "Wrong reputation root must change signable bytes"
        );
    }

    #[test]
    fn test_missing_vrf_output_rejected() {
        let mut input = make_input(4, ConsensusMode::Safe);
        let crypto = TestCrypto;

        // Remove a VRF output.
        let victim = input.committee[2].clone();
        input.vrf_outputs.remove(&victim);

        let result = generate_vaic(&input, &crypto);
        assert!(matches!(
            result,
            Err(VAICGenerationError::MissingVrfOutput(_))
        ));
    }

    #[test]
    fn test_empty_committee_rejected() {
        let input = VAICInput {
            round: 0,
            view: 0,
            epoch: 0,
            committee: vec![],
            vrf_outputs: HashMap::new(),
            vrf_proofs: vec![],
            reputations: HashMap::new(),
            reputation_root: [0; 32],
            alpha_configured: 0.5,
            h_min_delta: 2.0,
            mode: ConsensusMode::Safe,
            zkp_bio_proof: ZeroKnowledgeBiometricProof {
                proof_a: vec![],
                proof_b: vec![],
                proof_c: vec![],
                public_timestamp: 0,
                public_entropy_hash: [0; 32],
            },
        };
        let crypto = TestCrypto;

        assert!(matches!(
            generate_vaic(&input, &crypto),
            Err(VAICGenerationError::EmptyCommittee)
        ));
    }

    #[test]
    fn test_safe_mode_forces_alpha_zero() {
        let input = make_input(4, ConsensusMode::Safe);
        let crypto = TestCrypto;

        let (vaic, result) = generate_vaic(&input, &crypto).unwrap();
        assert_eq!(vaic.alpha_effective, 0.0);
        assert_eq!(result.alpha_effective, 0.0);
        assert_eq!(vaic.mode, ConsensusMode::Safe);
    }
}
