use crate::byzantine_sim::ByzantineBehavior;
use crate::deterministic_net::DeterministicNetwork;
use crate::scenarios::Scenario;
use aiqbft_core::ports::CryptoPort;
use aiqbft_core::state_machine::{ConsensusStateMachine, State};
use aiqbft_types::block::{Block, BlockHeader};
use aiqbft_types::consensus::{CommitCertificate, ConsensusMessage};
use aiqbft_types::crypto::{DilithiumPublicKey, DilithiumSignature, Hash256, VrfOutput, VrfProof};
use aiqbft_types::mode::ConsensusMode;
use aiqbft_types::vaic::{VerifiableAIInfluenceCertificate, ZeroKnowledgeBiometricProof};
use aiqbft_types::validator::{ValidatorId, ValidatorInfo, ValidatorSet};
use std::collections::HashMap;

#[derive(Debug)]
pub struct HardTestResult {
    pub finalized_blocks: u64,
    pub safety_violations: usize,
    pub timeouts: usize,
    pub certificates_generated: usize,
}

pub struct TestCrypto {
    pub local_id: ValidatorId,
}
impl CryptoPort for TestCrypto {
    fn dilithium_sign(&self, _msg: &[u8]) -> DilithiumSignature {
        DilithiumSignature(vec![0u8; 32])
    }
    fn dilithium_verify(
        &self,
        _pk: &DilithiumPublicKey,
        _msg: &[u8],
        _sig: &DilithiumSignature,
    ) -> bool {
        true
    }
    fn vrf_compute(&self, _seed: &[u8]) -> (VrfOutput, VrfProof) {
        (VrfOutput(vec![0u8; 32]), VrfProof(vec![0u8; 32]))
    }
    fn vrf_verify(
        &self,
        _pk: &DilithiumPublicKey,
        _seed: &[u8],
        _proof: &VrfProof,
    ) -> Option<VrfOutput> {
        Some(VrfOutput(vec![0u8; 32]))
    }
    fn sha256(&self, _data: &[u8]) -> Hash256 {
        [0u8; 32]
    }
    fn merkle_root(&self, _leaves: &[Vec<u8>]) -> Hash256 {
        [0u8; 32]
    }
    fn local_validator_id(&self) -> ValidatorId {
        self.local_id.clone()
    }
    fn local_public_key(&self) -> DilithiumPublicKey {
        DilithiumPublicKey(vec![0u8; 32])
    }
    fn verify_zk_snark(&self, _proof: &ZeroKnowledgeBiometricProof) -> bool {
        true
    }
}

pub struct HardScenarioRunner {
    pub scenario: Scenario,
    pub nodes: HashMap<ValidatorId, ConsensusStateMachine>,
    pub network: DeterministicNetwork,
    pub tick_limit: u64,
}

impl HardScenarioRunner {
    pub fn new(scenario: Scenario) -> Self {
        let mut validators: Vec<ValidatorInfo> = (0..scenario.validator_count)
            .map(|i| {
                let id = ValidatorId::from_index(i as u32);
                ValidatorInfo {
                    id: id.clone(),
                    dilithium_pk: DilithiumPublicKey(vec![0u8; 32]),
                }
            })
            .collect();
        validators.sort_by_key(|v| v.id.0.clone());
        let committee = ValidatorSet::new(validators);
        let mut nodes = HashMap::new();
        for i in 0..scenario.validator_count {
            let id = ValidatorId::from_index(i as u32);
            let sm = ConsensusStateMachine::new(
                1,
                committee.clone(),
                id.clone(),
                ConsensusMode::AiAugmented,
            );
            nodes.insert(id, sm);
        }
        Self {
            scenario,
            nodes,
            network: DeterministicNetwork::new(),
            tick_limit: 1000,
        }
    }

    pub fn run(&mut self) -> HardTestResult {
        let mut result = HardTestResult {
            finalized_blocks: 0,
            safety_violations: 0,
            timeouts: 0,
            certificates_generated: 0,
        };
        for sm in self.nodes.values_mut() {
            let _ = sm.transition_t1_genesis_or_new_round(true);
        }

        let mut current_tick = 0;
        let mut finalized_hashes = HashMap::new();
        let mut validator_ids: Vec<ValidatorId> = self.nodes.keys().cloned().collect();
        validator_ids.sort_by_key(|id| id.0.clone());

        while current_tick < self.tick_limit
            && result.finalized_blocks < self.scenario.target_blocks
        {
            current_tick += 1;
            let leader_idx = (result.finalized_blocks as usize) % self.scenario.validator_count;
            let current_leader_id = validator_ids[leader_idx].clone();

            for (id, sm) in self.nodes.iter_mut() {
                if sm.state() == State::LeaderElection {
                    let vaic = VerifiableAIInfluenceCertificate {
                        round: sm.context().round,
                        view: sm.context().view,
                        epoch: 0,
                        committee_root: [0u8; 32],
                        reputation_root: [0u8; 32],
                        vrf_proofs: vec![],
                        alpha_effective: 0.1,
                        entropy_computed: 10.0,
                        entropy_minimum: 1.0,
                        leader_index: leader_idx as u32,
                        mode: ConsensusMode::AiAugmented,
                        zkp_bio_proof: ZeroKnowledgeBiometricProof {
                            proof_a: vec![],
                            proof_b: vec![],
                            proof_c: vec![],
                            public_timestamp: 0,
                            public_entropy_hash: [0; 32],
                        },
                        signature: DilithiumSignature(vec![0u8; 32]),
                        signer: current_leader_id.clone(),
                    };
                    let _ = sm.transition_t2_leader_determined(
                        current_leader_id.clone(),
                        vaic.clone(),
                        true,
                    );

                    if *id == current_leader_id {
                        let behavior = self
                            .scenario
                            .byzantine_validators
                            .iter()
                            .find(|v| v.id == *id && v.is_active(current_tick))
                            .map(|v| v.behavior.clone())
                            .unwrap_or(ByzantineBehavior::Honest);
                        if behavior == ByzantineBehavior::Silent {
                            continue;
                        }

                        let block = Block {
                            header: BlockHeader {
                                height: sm.context().height,
                                round: sm.context().round,
                                view: sm.context().view,
                                parent_hash: [0u8; 32],
                                state_root: [0u8; 32],
                                transactions_root: [0u8; 32],
                                timestamp: 0,
                                proposer: id.clone(),
                                vaic: vaic.clone(),
                                mode: ConsensusMode::AiAugmented,
                                mode_attestation: None,
                            },
                            transactions: vec![],
                            commit_certificate: CommitCertificate {
                                height: 0,
                                view: 0,
                                block_hash: [0u8; 32],
                                commit_signatures: vec![],
                            },
                        };
                        let msg = ConsensusMessage::PrePrepare {
                            block: Box::new(block.clone()),
                            vaic: Box::new(vaic.clone()),
                            signature: DilithiumSignature(vec![0u8; 32]),
                        };
                        self.network.broadcast(id.clone(), msg, 0);
                    }
                }
            }

            let ready_messages = self.network.tick();
            for in_flight in ready_messages {
                let target_ids = match &in_flight.to {
                    Some(id) => vec![id.clone()],
                    None => validator_ids.clone(),
                };
                for target_id in target_ids {
                    if let Some(sm) = self.nodes.get_mut(&target_id) {
                        let crypto = TestCrypto {
                            local_id: target_id.clone(),
                        };
                        match &in_flight.message {
                            ConsensusMessage::PrePrepare {
                                block,
                                vaic,
                                signature,
                            } => {
                                if let Ok(_) = sm.transition_t3_valid_pre_prepare(
                                    (**block).clone(),
                                    (**vaic).clone(),
                                    signature,
                                    &crypto,
                                    true,
                                ) {
                                    let vote = ConsensusMessage::Prepare {
                                        height: sm.context().height,
                                        view: sm.context().view,
                                        block_hash: block.hash(),
                                        validator: target_id.clone(),
                                        signature: DilithiumSignature(vec![0x11; 32]),
                                    };
                                    // Apply vote locally then broadcast
                                    let _ = sm.add_prepare_vote(
                                        target_id.clone(),
                                        DilithiumSignature(vec![0x11; 32]),
                                        sm.context().height,
                                        sm.context().view,
                                        block.hash(),
                                        &crypto,
                                    );
                                    self.network.broadcast(target_id.clone(), vote, 0);
                                }
                            }
                            ConsensusMessage::Prepare {
                                height,
                                view,
                                block_hash,
                                validator,
                                signature,
                            } => {
                                if target_id != in_flight.from {
                                    let _ = sm.add_prepare_vote(
                                        validator.clone(),
                                        signature.clone(),
                                        *height,
                                        *view,
                                        *block_hash,
                                        &crypto,
                                    );
                                }
                                if sm.has_prepare_quorum() && sm.state() == State::Prepare {
                                    let _ = sm.transition_t4_quorum_prepares();
                                    let vote = ConsensusMessage::Commit {
                                        height: sm.context().height,
                                        view: sm.context().view,
                                        block_hash: *block_hash,
                                        validator: target_id.clone(),
                                        signature: DilithiumSignature(vec![0x22; 32]),
                                    };
                                    let _ = sm.add_commit_vote(
                                        target_id.clone(),
                                        DilithiumSignature(vec![0x22; 32]),
                                        sm.context().height,
                                        sm.context().view,
                                        *block_hash,
                                        &crypto,
                                    );
                                    self.network.broadcast(target_id.clone(), vote, 0);
                                }
                            }
                            ConsensusMessage::Commit {
                                height,
                                view,
                                block_hash,
                                validator,
                                signature,
                            } => {
                                if target_id != in_flight.from {
                                    let _ = sm.add_commit_vote(
                                        validator.clone(),
                                        signature.clone(),
                                        *height,
                                        *view,
                                        *block_hash,
                                        &crypto,
                                    );
                                }
                                if sm.has_commit_quorum() && sm.state() == State::Commit {
                                    if let Ok((block, _)) = sm.transition_t5_quorum_commits() {
                                        let h = block.header.height;
                                        let hash = block.hash();
                                        if !finalized_hashes.values().any(|&v| v == hash) {
                                            finalized_hashes.insert(h, hash);
                                            result.finalized_blocks += 1;
                                        }
                                        let _ = sm.transition_t8_next_round(true, true);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        result
    }
}
