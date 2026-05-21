//! Block and BlockHeader types for AI-QBFT.
//!
//! Every block contains a VAIC in its header (RULE 4).
//! Mode transitions include a ModeAttestation in the first block after the change.

use crate::consensus::CommitCertificate;
use crate::crypto::Hash256;
use crate::mode::{ConsensusMode, ModeAttestation, TransitionDirection, TriggerReason};
use crate::vaic::VerifiableAIInfluenceCertificate;
use crate::validator::ValidatorId;

/// A finalized block in the AI-QBFT chain.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Block header containing metadata, VAIC, and mode information.
    pub header: BlockHeader,
    /// Ordered list of transactions in this block.
    pub transactions: Vec<Transaction>,
    /// Commit certificate: 2f+1 COMMIT signatures proving consensus.
    pub commit_certificate: CommitCertificate,
}

impl Block {
    /// Compute the block hash as SHA-256 of canonical header bytes.
    pub fn hash(&self) -> Hash256 {
        self.header.canonical_hash_input()
    }
}

/// Block header containing consensus metadata and cryptographic proofs.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockHeader {
    /// Sequential block height, starting from 0 (genesis).
    pub height: u64,
    /// Consensus round (may differ from height due to empty rounds).
    pub round: u64,
    /// View number within the round (increases on view change).
    pub view: u64,
    /// Hash of the parent block (all zeros for genesis).
    pub parent_hash: Hash256,
    /// Merkle root of the state after applying this block's transactions.
    pub state_root: Hash256,
    /// Merkle root of the transactions in this block.
    pub transactions_root: Hash256,
    /// Unix timestamp in milliseconds when the block was proposed.
    pub timestamp: u64,
    /// ValidatorId of the block proposer (leader for this round).
    pub proposer: ValidatorId,
    /// Verifiable AI Influence Certificate — present on EVERY block (RULE 4).
    pub vaic: VerifiableAIInfluenceCertificate,
    /// Current consensus mode.
    pub mode: ConsensusMode,
    /// Mode attestation certificate, present only on the first block after a mode transition (RULE 6).
    pub mode_attestation: Option<ModeAttestation>,
}

impl BlockHeader {
    /// Produce the canonical block-header hash.
    ///
    /// Uses a local SHA-256 implementation so the hash remains cryptographic
    /// without adding dependencies to `aiqbft-types`.
    pub fn canonical_hash_input(&self) -> Hash256 {
        let mut input = Vec::new();
        input.extend_from_slice(&self.height.to_be_bytes());
        input.extend_from_slice(&self.round.to_be_bytes());
        input.extend_from_slice(&self.view.to_be_bytes());
        input.extend_from_slice(&self.parent_hash);
        input.extend_from_slice(&self.state_root);
        input.extend_from_slice(&self.transactions_root);
        input.extend_from_slice(&self.timestamp.to_be_bytes());
        push_len_prefixed(&mut input, &self.proposer.0);

        // Bind the full VAIC payload to the block hash.
        let vaic_signable = self.vaic.signable_bytes();
        push_len_prefixed(&mut input, &vaic_signable);
        push_len_prefixed(&mut input, &self.vaic.signature.0);
        push_len_prefixed(&mut input, &self.vaic.signer.0);

        input.push(mode_to_byte(self.mode));
        encode_mode_attestation(&mut input, self.mode_attestation.as_ref());

        sha256(&input)
    }
}

/// A transaction in the AI-QBFT chain.
/// Opaque at the consensus layer — consensus doesn't interpret transaction contents.
#[derive(Clone, Debug, PartialEq)]
pub struct Transaction {
    /// Raw transaction bytes.
    pub data: Vec<u8>,
}

fn push_len_prefixed(buf: &mut Vec<u8>, bytes: &[u8]) {
    let len = bytes.len() as u32;
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(bytes);
}

fn mode_to_byte(mode: ConsensusMode) -> u8 {
    match mode {
        ConsensusMode::AiAugmented => 0,
        ConsensusMode::Safe => 1,
    }
}

fn encode_mode_attestation(buf: &mut Vec<u8>, mode_attestation: Option<&ModeAttestation>) {
    match mode_attestation {
        None => buf.push(0x00),
        Some(att) => {
            buf.push(0x01);
            // transition
            buf.push(match att.transition.direction {
                TransitionDirection::Degradation => 0,
                TransitionDirection::Recovery => 1,
            });
            buf.push(mode_to_byte(att.transition.from_mode));
            buf.push(mode_to_byte(att.transition.to_mode));
            encode_trigger_reason(buf, &att.transition.reason);
            buf.extend_from_slice(&att.transition.proposed_at_height.to_be_bytes());
            buf.extend_from_slice(&att.transition.proposed_at_epoch.to_be_bytes());

            // evidence
            push_len_prefixed(buf, &att.evidence);
            buf.extend_from_slice(&att.evidence_hash);

            // signatures
            let sig_count = att.attestation_signatures.len() as u32;
            buf.extend_from_slice(&sig_count.to_be_bytes());
            for vote in &att.attestation_signatures {
                push_len_prefixed(buf, &vote.validator_id.0);
                push_len_prefixed(buf, &vote.signature.0);
            }
        }
    }
}

fn encode_trigger_reason(buf: &mut Vec<u8>, reason: &TriggerReason) {
    match reason {
        TriggerReason::EntropyViolation => buf.push(0),
        TriggerReason::VAICFailure => buf.push(1),
        TriggerReason::ReputationStale => buf.push(2),
        TriggerReason::AILatencyExceeded => buf.push(3),
        TriggerReason::AIServiceDown => buf.push(4),
        TriggerReason::RecoveryApproved => buf.push(5),
        TriggerReason::GenesisCeremony { stage } => {
            buf.push(6);
            buf.push(*stage);
        }
    }
}

fn sha256(message: &[u8]) -> Hash256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (message.len() as u64) * 8;
    let mut padded = message.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, bytes) in chunk.chunks_exact(4).enumerate().take(16) {
            w[i] = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        out[(i * 4)..(i * 4 + 4)].copy_from_slice(&val.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consensus::CommitCertificate;
    use crate::crypto::{DilithiumSignature, VrfProof};
    use crate::mode::{AttestationVote, ModeTransition};
    use crate::vaic::ZeroKnowledgeBiometricProof;

    fn sample_attestation() -> ModeAttestation {
        ModeAttestation {
            transition: ModeTransition {
                direction: TransitionDirection::Degradation,
                from_mode: ConsensusMode::AiAugmented,
                to_mode: ConsensusMode::Safe,
                reason: TriggerReason::EntropyViolation,
                proposed_at_height: 10,
                proposed_at_epoch: 2,
            },
            evidence: vec![1, 2, 3],
            evidence_hash: [8; 32],
            attestation_signatures: vec![AttestationVote {
                validator_id: ValidatorId::from_index(1),
                signature: DilithiumSignature(vec![0xAA; 64]),
            }],
        }
    }

    fn sample_header() -> BlockHeader {
        BlockHeader {
            height: 1,
            round: 2,
            view: 3,
            parent_hash: [1; 32],
            state_root: [2; 32],
            transactions_root: [3; 32],
            timestamp: 1234,
            proposer: ValidatorId::from_index(0),
            vaic: VerifiableAIInfluenceCertificate {
                round: 2,
                view: 3,
                epoch: 0,
                committee_root: [4; 32],
                reputation_root: [5; 32],
                vrf_proofs: vec![VrfProof(vec![7; 32])],
                alpha_effective: 0.0,
                entropy_computed: 1.0,
                entropy_minimum: 0.5,
                leader_index: 0,
                mode: ConsensusMode::Safe,
                zkp_bio_proof: ZeroKnowledgeBiometricProof {
                    proof_a: vec![1, 2, 3],
                    proof_b: vec![4, 5, 6],
                    proof_c: vec![7, 8, 9],
                    public_timestamp: 1234567890,
                    public_entropy_hash: [0xEE; 32],
                },
                signature: DilithiumSignature(vec![9; 64]),
                signer: ValidatorId::from_index(0),
            },
            mode: ConsensusMode::Safe,
            mode_attestation: None,
        }
    }

    #[test]
    fn test_block_hash_deterministic() {
        let header = sample_header();
        assert_eq!(header.canonical_hash_input(), header.canonical_hash_input());
    }

    #[test]
    fn test_block_hash_changes_on_header_mutation() {
        let mut a = sample_header();
        let mut b = sample_header();
        b.timestamp += 1;
        assert_ne!(a.canonical_hash_input(), b.canonical_hash_input());

        a.mode_attestation = Some(sample_attestation());
        assert_ne!(a.canonical_hash_input(), b.canonical_hash_input());
    }

    #[test]
    fn test_block_hash_used_by_block() {
        let header = sample_header();
        let block = Block {
            header: header.clone(),
            transactions: vec![],
            commit_certificate: CommitCertificate {
                height: 1,
                view: 0,
                block_hash: [0; 32],
                commit_signatures: vec![],
            },
        };
        assert_eq!(block.hash(), header.canonical_hash_input());
    }

    #[test]
    fn test_block_hash_binds_vaic_signature_and_signer() {
        let a = sample_header();
        let mut b = sample_header();
        b.vaic.signature.0[0] ^= 0xFF;
        assert_ne!(a.canonical_hash_input(), b.canonical_hash_input());

        let mut c = sample_header();
        c.vaic.signer = ValidatorId::from_index(3);
        assert_ne!(a.canonical_hash_input(), c.canonical_hash_input());
    }

    #[test]
    fn test_block_hash_changes_when_mode_attestation_changes() {
        let mut a = sample_header();
        let mut b = sample_header();
        a.mode_attestation = Some(sample_attestation());
        b.mode_attestation = Some(sample_attestation());
        assert_eq!(a.canonical_hash_input(), b.canonical_hash_input());

        // Change a deep attestation field: must change hash.
        b.mode_attestation
            .as_mut()
            .expect("attestation exists")
            .transition
            .reason = TriggerReason::AIServiceDown;
        assert_ne!(a.canonical_hash_input(), b.canonical_hash_input());
    }
}
