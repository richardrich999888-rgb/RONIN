//! VAIC (Verifiable AI Influence Certificate) verification.
//!
//! Verifies per-round cryptographic certificates proving the entropy
//! constraint was satisfied during leader selection. Every block must
//! contain a valid VAIC (RULE 4). Invalid VAIC = block rejected.
//!
//! Verification steps:
//! 1. Reputation root matches epoch-committed root.
//! 2. All VRF proofs are valid.
//! 3. Recomputed entropy matches certificate claim.
//! 4. Entropy >= H_min.
//! 5. Leader index matches argmax of weights.
//! 6. Dilithium-3 signature is valid.

use crate::leader_selection;
use crate::ports::CryptoPort;
use aiqbft_types::crypto::{Hash256, VrfOutput};
use aiqbft_types::mode::ConsensusMode;
use aiqbft_types::vaic::{VAICError, VerifiableAIInfluenceCertificate};
use aiqbft_types::validator::{ValidatorId, ValidatorSet};
use std::collections::HashMap;

/// Epoch state needed for VAIC verification.
/// Contains the committed reputation root and committee information.
#[derive(Clone, Debug)]
pub struct EpochState {
    /// The epoch number.
    pub epoch: u64,
    /// Merkle root of reputation scores committed at epoch start.
    pub committed_reputation_root: Hash256,
    /// Committee Merkle root.
    pub committed_committee_root: Hash256,
    /// The validator set for this epoch.
    pub committee: ValidatorSet,
    /// Reputation scores for each validator (committed at epoch start).
    pub reputation_scores: HashMap<ValidatorId, f64>,
}

/// Verify a VAIC certificate against the epoch state.
///
/// This is the main VAIC verification entry point. All 6 verification
/// steps are performed in order. Failure at any step returns immediately.
///
/// # Arguments
///
/// * `cert` - The VAIC certificate to verify.
/// * `epoch_state` - The committed epoch state for cross-referencing.
/// * `crypto` - Crypto port for VRF verification and signature checking.
///
/// # Returns
///
/// `Ok(())` if the certificate is valid, `Err(VAICError)` with the specific failure.
pub fn verify_vaic(
    cert: &VerifiableAIInfluenceCertificate,
    epoch_state: &EpochState,
    crypto: &dyn CryptoPort,
) -> Result<(), VAICError> {
    // Step 0: Verify epoch matches.
    if cert.epoch != epoch_state.epoch {
        return Err(VAICError::EpochMismatch);
    }

    // Step 0.5: Verify biometric ZKP.
    if !crypto.verify_zk_snark(&cert.zkp_bio_proof) {
        return Err(VAICError::InvalidBiometricZKP);
    }

    // Step 1: Verify reputation root matches epoch-committed root.
    if cert.reputation_root != epoch_state.committed_reputation_root {
        return Err(VAICError::ReputationRootMismatch);
    }

    // Step 1b: Verify committee root matches.
    if cert.committee_root != epoch_state.committed_committee_root {
        return Err(VAICError::CommitteeRootMismatch);
    }

    // Step 2: Verify all VRF proofs and collect outputs.
    if cert.vrf_proofs.len() != epoch_state.committee.len() {
        return Err(VAICError::InvalidVrfProof(cert.vrf_proofs.len()));
    }

    let round_seed = compute_round_seed(cert.round, cert.view);
    let mut vrf_outputs: HashMap<ValidatorId, VrfOutput> = HashMap::new();

    for (i, proof) in cert.vrf_proofs.iter().enumerate() {
        let validator_info = &epoch_state.committee.validators[i];
        match crypto.vrf_verify(&validator_info.dilithium_pk, &round_seed, proof) {
            Some(output) => {
                vrf_outputs.insert(validator_info.id.clone(), output);
            }
            None => {
                return Err(VAICError::InvalidVrfProof(i));
            }
        }
    }

    // Step 3: Reconstruct weights and verify entropy.
    let committee_ids: Vec<ValidatorId> = epoch_state.committee.validator_ids();

    let weights = leader_selection::compute_weights(
        &committee_ids,
        &vrf_outputs,
        &epoch_state.reputation_scores,
        cert.alpha_effective,
    );
    let probs = leader_selection::normalize(&weights);
    let entropy = leader_selection::shannon_entropy(&probs);

    // Step 4: Verify entropy claim matches computation.
    // Use epsilon tolerance for floating-point comparison.
    if (entropy - cert.entropy_computed).abs() > 1e-10 {
        return Err(VAICError::EntropyMismatch);
    }

    // Step 4b: Verify entropy is above minimum.
    if entropy < cert.entropy_minimum - 1e-10 {
        return Err(VAICError::EntropyBelowMinimum);
    }

    // Step 5: Verify leader is correct argmax.
    let (leader_idx, _) = leader_selection::argmax(&weights);
    if leader_idx != cert.leader_index as usize {
        return Err(VAICError::WrongLeader);
    }

    // Step 5b: Verify alpha is valid.
    if cert.alpha_effective < 0.0 {
        return Err(VAICError::InvalidAlpha);
    }

    // Step 5c: Verify mode consistency.
    if cert.mode == ConsensusMode::Safe && cert.alpha_effective != 0.0 {
        return Err(VAICError::ModeMismatch);
    }

    // Step 6: Verify Dilithium-3 signature.
    let signer_idx = cert.leader_index as usize;
    if signer_idx >= epoch_state.committee.len() {
        return Err(VAICError::WrongLeader);
    }
    let signer_info = &epoch_state.committee.validators[signer_idx];
    if cert.signer != signer_info.id {
        return Err(VAICError::SignerMismatch);
    }
    let signer_pk = &signer_info.dilithium_pk;
    let signable = cert.signable_bytes();

    if !crypto.dilithium_verify(signer_pk, &signable, &cert.signature) {
        return Err(VAICError::InvalidSignature);
    }

    Ok(())
}

/// Compute the round seed used as VRF input.
///
/// Deterministic: round || view in big-endian.
///
/// # Arguments
///
/// * `round` - Consensus round number.
/// * `view` - View number within the round.
///
/// # Returns
///
/// 16-byte seed.
pub fn compute_round_seed(round: u64, view: u64) -> Vec<u8> {
    let mut seed = Vec::with_capacity(16);
    seed.extend_from_slice(&round.to_be_bytes());
    seed.extend_from_slice(&view.to_be_bytes());
    seed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::CryptoPort;
    use crate::vaic_generator::{self, VAICInput};
    use aiqbft_types::crypto::{DilithiumPublicKey, DilithiumSignature, VrfOutput, VrfProof};
    use aiqbft_types::mode::ConsensusMode;
    use aiqbft_types::vaic::ZeroKnowledgeBiometricProof;
    use aiqbft_types::validator::{ValidatorId, ValidatorInfo, ValidatorSet};

    /// Crypto port that produces verifiable outputs for testing.
    struct VerifiableCrypto;

    impl CryptoPort for VerifiableCrypto {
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
            proof: &VrfProof,
        ) -> Option<VrfOutput> {
            // Return deterministic VRF output based on proof content to make leader selection match.
            // We use the first byte of the proof to seed the output.
            let seed_byte = proof.0.first().copied().unwrap_or(0);
            let base = (seed_byte as u64 + 1) * (u64::MAX / 5);
            Some(VrfOutput(base.to_be_bytes().to_vec()))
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

    /// Crypto that rejects signatures (for testing invalid sig path).
    struct RejectSigCrypto;

    impl CryptoPort for RejectSigCrypto {
        fn dilithium_sign(&self, _msg: &[u8]) -> DilithiumSignature {
            DilithiumSignature(vec![0xAA; 64])
        }
        fn dilithium_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _msg: &[u8],
            _sig: &DilithiumSignature,
        ) -> bool {
            false // Always reject
        }
        fn vrf_compute(&self, _seed: &[u8]) -> (VrfOutput, VrfProof) {
            (VrfOutput(vec![0x80; 8]), VrfProof(vec![0; 32]))
        }
        fn vrf_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _seed: &[u8],
            proof: &VrfProof,
        ) -> Option<VrfOutput> {
            let seed_byte = proof.0.first().copied().unwrap_or(0);
            let base = (seed_byte as u64 + 1) * (u64::MAX / 5);
            Some(VrfOutput(base.to_be_bytes().to_vec()))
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

    /// Crypto that fails VRF verification for the first proof.
    struct RejectFirstVrfCrypto;

    impl CryptoPort for RejectFirstVrfCrypto {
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
            proof: &VrfProof,
        ) -> Option<VrfOutput> {
            if proof.0.first().copied() == Some(0) {
                return None;
            }
            let seed_byte = proof.0.first().copied().unwrap_or(0);
            let base = (seed_byte as u64 + 1) * (u64::MAX / 5);
            Some(VrfOutput(base.to_be_bytes().to_vec()))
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

    /// Crypto that rejects ZKP (for testing invalid zkp path).
    struct RejectZkpCrypto;

    impl CryptoPort for RejectZkpCrypto {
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
            proof: &VrfProof,
        ) -> Option<VrfOutput> {
            let seed_byte = proof.0.first().copied().unwrap_or(0);
            let base = (seed_byte as u64 + 1) * (u64::MAX / 5);
            Some(VrfOutput(base.to_be_bytes().to_vec()))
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
            false // Always reject
        }
    }

    fn make_test_setup(n: usize) -> (VAICInput, EpochState) {
        let committee: Vec<ValidatorId> =
            (0..n).map(|i| ValidatorId::from_index(i as u32)).collect();
        let validator_set = ValidatorSet::new(
            (0..n)
                .map(|i| ValidatorInfo {
                    id: ValidatorId::from_index(i as u32),
                    dilithium_pk: DilithiumPublicKey(vec![i as u8; 32]),
                })
                .collect(),
        );

        // Use deterministic VRF outputs matching the VerifiableCrypto.vrf_verify behavior.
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

        let input = VAICInput {
            round: 1,
            view: 0,
            epoch: 0,
            committee: committee.clone(),
            vrf_outputs,
            vrf_proofs,
            reputations: reputations.clone(),
            reputation_root: [0xDD; 32],
            alpha_configured: 0.5,
            h_min_delta: 2.0,
            mode: ConsensusMode::Safe,
            zkp_bio_proof: ZeroKnowledgeBiometricProof {
                proof_a: vec![1, 2, 3],
                proof_b: vec![4, 5, 6],
                proof_c: vec![7, 8, 9],
                public_timestamp: 1234567890,
                public_entropy_hash: [0xEE; 32],
            },
        };

        let epoch_state = EpochState {
            epoch: 0,
            committed_reputation_root: [0xDD; 32],
            committed_committee_root: [0xCC; 32], // matches mock merkle_root
            committee: validator_set,
            reputation_scores: reputations,
        };

        (input, epoch_state)
    }

    #[test]
    fn test_valid_vaic_verifies() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        // Generate VAIC.
        let (vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();

        // Verify — should pass.
        let result = verify_vaic(&vaic, &epoch_state, &crypto);
        assert!(result.is_ok(), "Valid VAIC should verify: {:?}", result);
    }

    #[test]
    fn test_wrong_reputation_root_fails() {
        let (input, mut epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();

        // Tamper with epoch state reputation root.
        epoch_state.committed_reputation_root = [0xFF; 32];

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::ReputationRootMismatch)
        );
    }

    #[test]
    fn test_epoch_mismatch_fails() {
        let (input, mut epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
        epoch_state.epoch = 999;

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::EpochMismatch)
        );
    }

    #[test]
    fn test_invalid_signature_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let gen_crypto = VerifiableCrypto;
        let verify_crypto = RejectSigCrypto;

        let (vaic, _) = vaic_generator::generate_vaic(&input, &gen_crypto).unwrap();

        // Verify with rejecting crypto — should fail at signature step.
        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &verify_crypto),
            Err(VAICError::InvalidSignature)
        );
    }

    #[test]
    fn test_invalid_zkp_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let gen_crypto = VerifiableCrypto;
        let verify_crypto = RejectZkpCrypto;

        let (vaic, _) = vaic_generator::generate_vaic(&input, &gen_crypto).unwrap();

        // Verify with rejecting ZKP crypto — should fail at step 0.5.
        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &verify_crypto),
            Err(VAICError::InvalidBiometricZKP)
        );
    }

    #[test]
    fn test_tampered_entropy_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (mut vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();

        // Tamper with entropy (but don't re-sign).
        vaic.entropy_computed = 999.0;

        // This should fail at entropy mismatch (step 4) or signature (step 6).
        let result = verify_vaic(&vaic, &epoch_state, &crypto);
        assert!(result.is_err());
    }

    #[test]
    fn test_wrong_committee_root_fails() {
        let (input, mut epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();

        epoch_state.committed_committee_root = [0xFF; 32];

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::CommitteeRootMismatch)
        );
    }

    #[test]
    fn test_signer_mismatch_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (mut vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
        vaic.signer = ValidatorId::from_index(99);

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::SignerMismatch)
        );
    }

    #[test]
    fn test_vrf_proof_count_mismatch_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (mut vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
        vaic.vrf_proofs.pop();

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::InvalidVrfProof(3))
        );
    }

    #[test]
    fn test_invalid_vrf_proof_rejected_at_index() {
        let (input, epoch_state) = make_test_setup(4);
        let gen_crypto = VerifiableCrypto;
        let verify_crypto = RejectFirstVrfCrypto;

        let (vaic, _) = vaic_generator::generate_vaic(&input, &gen_crypto).unwrap();

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &verify_crypto),
            Err(VAICError::InvalidVrfProof(0))
        );
    }

    #[test]
    fn test_entropy_below_minimum_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (mut vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
        vaic.entropy_minimum = vaic.entropy_computed + 0.01;

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::EntropyBelowMinimum)
        );
    }

    #[test]
    fn test_negative_alpha_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (mut vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
        vaic.alpha_effective = -0.5;

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::InvalidAlpha)
        );
    }

    #[test]
    fn test_safe_mode_with_nonzero_alpha_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (mut vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
        vaic.alpha_effective = 0.25;

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::ModeMismatch)
        );
    }

    #[test]
    fn test_leader_index_out_of_range_fails() {
        let (input, epoch_state) = make_test_setup(4);
        let crypto = VerifiableCrypto;

        let (mut vaic, _) = vaic_generator::generate_vaic(&input, &crypto).unwrap();
        vaic.leader_index = u32::MAX;

        assert_eq!(
            verify_vaic(&vaic, &epoch_state, &crypto),
            Err(VAICError::WrongLeader)
        );
    }

    #[test]
    fn test_round_seed_deterministic() {
        let seed1 = compute_round_seed(42, 7);
        let seed2 = compute_round_seed(42, 7);
        assert_eq!(seed1, seed2);

        let seed3 = compute_round_seed(42, 8);
        assert_ne!(seed1, seed3);
    }
}
