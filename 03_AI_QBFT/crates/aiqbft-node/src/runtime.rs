//! Consensus runtime: the event loop that drives the state machine.
//!
//! Receives `ConsensusMessage` from the gRPC server channel, dispatches
//! them to the `ConsensusStateMachine`, and broadcasts responses via
//! `GrpcNetwork`.

use aiqbft_core::ports::{CryptoPort, NetworkPort};
use aiqbft_core::state_machine::{ConsensusStateMachine, State};
use aiqbft_crypto::RealCrypto;
use aiqbft_network::GrpcNetwork;
use aiqbft_storage::InMemoryStore;
use aiqbft_types::block::{Block, BlockHeader, Transaction};
use aiqbft_types::consensus::{CommitCertificate, ConsensusMessage};
use aiqbft_types::crypto::{DilithiumSignature, VrfProof};
use aiqbft_types::mode::ConsensusMode;
use aiqbft_types::vaic::{VerifiableAIInfluenceCertificate, ZeroKnowledgeBiometricProof};
use aiqbft_types::validator::{ValidatorId, ValidatorSet};

use aiqbft_core::ports::StoragePort;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc;

/// Metrics collected during consensus.
#[derive(Debug, Default)]
pub struct Metrics {
    pub messages_received: AtomicU64,
    pub messages_sent: AtomicU64,
    pub invalid_signatures_rejected: AtomicU64,
    pub blocks_finalized: AtomicU64,
    pub consensus_latency_ms: AtomicU64,
}

/// Node runtime configuration.
pub struct RuntimeConfig {
    pub node_id: u32,
    pub malicious: bool,
    pub timeout_ms: u64,
}

/// Run the consensus event loop.
pub async fn run(
    mut message_rx: mpsc::Receiver<ConsensusMessage>,
    crypto: Arc<RealCrypto>,
    network: Arc<GrpcNetwork>,
    store: Arc<InMemoryStore>,
    committee: ValidatorSet,
    config: RuntimeConfig,
) {
    let local_id = crypto.local_validator_id();
    let mode = ConsensusMode::Safe;
    let mut sm = ConsensusStateMachine::new(0, committee.clone(), local_id.clone(), mode);
    let metrics = Arc::new(Metrics::default());
    let round_start = Arc::new(std::sync::Mutex::new(Instant::now()));

    tracing::info!(
        "Node {} starting consensus, committee size: {}, quorum: {}",
        config.node_id, committee.len(), committee.quorum_size()
    );

    // ── Phase 1: T1 genesis ──
    if let Err(e) = sm.transition_t1_genesis_or_new_round(true) {
        tracing::error!("T1 genesis failed: {:?}", e);
        return;
    }
    tracing::info!("Node {} entered LEADER_ELECTION (height 0)", config.node_id);

    // ── Phase 2: Deterministic leader election (round-robin) ──
    // All nodes agree: leader for round R, view V = committee[(R + V) % N]
    let committee_ids = committee.validator_ids();
    let n = committee_ids.len();
    let leader_index = 0usize; // Round 0, View 0 → index 0
    let leader_id = committee_ids[leader_index].clone();

    tracing::info!(
        "Node {} leader = index {} ({:02x}{:02x}...), local = {:02x}{:02x}...",
        config.node_id, leader_index,
        leader_id.0[0], leader_id.0[1],
        local_id.0[0], local_id.0[1],
    );

    // Build VAIC (required for T2)
    let vaic = build_vaic(leader_index, &crypto, mode);

    if let Err(e) = sm.transition_t2_leader_determined(
        leader_id.clone(), vaic.clone(), true,
    ) {
        tracing::error!("T2 failed: {:?}", e);
        return;
    }

    // ── Phase 3: If we are the leader, propose a block ──
    let is_leader = leader_id == local_id;
    if is_leader {
        tracing::info!("🔷 Node {} IS the leader, proposing genesis block", config.node_id);
        let block = build_genesis_block(&local_id, &vaic, mode);

        // Sign the PRE_PREPARE
        let signable = ConsensusMessage::PrePrepare {
            block: Box::new(block.clone()),
            vaic: Box::new(vaic.clone()),
            signature: DilithiumSignature(vec![]),
        }.signable_bytes();
        let signature = crypto.dilithium_sign(&signable);

        // T3: self-transition
        if let Err(e) = sm.transition_t3_valid_pre_prepare(
            block.clone(), vaic.clone(), &signature, crypto.as_ref(), true,
        ) {
            tracing::error!("T3 self pre-prepare failed: {:?}", e);
            return;
        }

        // Broadcast PRE_PREPARE
        let msg = ConsensusMessage::PrePrepare {
            block: Box::new(block), vaic: Box::new(vaic), signature,
        };
        network.broadcast(msg);
        metrics.messages_sent.fetch_add(1, Ordering::Relaxed);

        // Also cast our own PREPARE vote
        let block_hash = sm.context().block_hash.unwrap();
        send_prepare(&mut sm, &crypto, &network, &local_id, block_hash, config.malicious, &metrics);

        *round_start.lock().unwrap() = Instant::now();
    } else {
        tracing::info!("Node {} is a follower, waiting for PRE_PREPARE", config.node_id);
    }

    // ── Phase 4: Message processing loop ──
    let timeout_duration = tokio::time::Duration::from_millis(config.timeout_ms);

    loop {
        let msg = tokio::select! {
            Some(m) = message_rx.recv() => m,
            _ = tokio::time::sleep(timeout_duration) => {
                if sm.state() == State::Finalized {
                    return;
                }
                tracing::warn!("Node {} timeout in state {:?}", config.node_id, sm.state());
                if sm.can_transition(aiqbft_core::state_machine::TransitionId::T6Timeout) {
                    let _ = sm.transition_t6_timeout(true);
                    let new_view = sm.context().view;
                    let vc_signable = ConsensusMessage::ViewChange {
                        new_view, highest_prepared: None,
                        validator: local_id.clone(),
                        signature: DilithiumSignature(vec![]),
                    }.signable_bytes();
                    let vc_sig = crypto.dilithium_sign(&vc_signable);
                    network.broadcast(ConsensusMessage::ViewChange {
                        new_view, highest_prepared: None,
                        validator: local_id.clone(), signature: vc_sig,
                    });
                }
                continue;
            }
        };

        metrics.messages_received.fetch_add(1, Ordering::Relaxed);

        match msg {
            ConsensusMessage::PrePrepare { block, vaic, signature } => {
                if sm.state() != State::PrePrepare {
                    tracing::debug!("Node {} ignoring PrePrepare in {:?}", config.node_id, sm.state());
                    continue;
                }

                match sm.transition_t3_valid_pre_prepare(
                    *block.clone(), *vaic, &signature, crypto.as_ref(), true,
                ) {
                    Ok(()) => {
                        tracing::info!("Node {} accepted PRE_PREPARE → PREPARE", config.node_id);
                        *round_start.lock().unwrap() = Instant::now();

                        let block_hash = sm.context().block_hash.unwrap();
                        send_prepare(&mut sm, &crypto, &network, &local_id, block_hash, config.malicious, &metrics);
                    }
                    Err(e) => {
                        tracing::warn!("Node {} rejected PRE_PREPARE: {:?}", config.node_id, e);
                        metrics.invalid_signatures_rejected.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }

            ConsensusMessage::Prepare { height, view, block_hash, validator, signature } => {
                if sm.state() != State::Prepare {
                    continue;
                }

                match sm.add_prepare_vote(
                    validator.clone(), signature, height, view, block_hash, crypto.as_ref(),
                ) {
                    Ok(count) => {
                        tracing::info!(
                            "Node {} PREPARE vote {}/{} from {:02x}{:02x}...",
                            config.node_id, count, committee.quorum_size(),
                            validator.0[0], validator.0[1],
                        );

                        if sm.has_prepare_quorum() {
                            if let Ok(()) = sm.transition_t4_quorum_prepares() {
                                tracing::info!("Node {} PREPARE quorum → COMMIT", config.node_id);
                                send_commit(&mut sm, &crypto, &network, &local_id, height, view, block_hash, config.malicious, &metrics);
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!("Node {} rejected PREPARE: {:?}", config.node_id, e);
                        metrics.invalid_signatures_rejected.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }

            ConsensusMessage::Commit { height, view, block_hash, validator, signature } => {
                if sm.state() != State::Commit {
                    continue;
                }

                match sm.add_commit_vote(
                    validator.clone(), signature, height, view, block_hash, crypto.as_ref(),
                ) {
                    Ok(count) => {
                        tracing::info!(
                            "Node {} COMMIT vote {}/{} from {:02x}{:02x}...",
                            config.node_id, count, committee.quorum_size(),
                            validator.0[0], validator.0[1],
                        );

                        if sm.has_commit_quorum() {
                            match sm.transition_t5_quorum_commits() {
                                Ok((block, _cert)) => {
                                    let elapsed = round_start.lock().unwrap().elapsed();
                                    metrics.consensus_latency_ms.store(elapsed.as_millis() as u64, Ordering::Relaxed);
                                    metrics.blocks_finalized.fetch_add(1, Ordering::Relaxed);

                                    if let Err(e) = store.store_block(&block) {
                                        tracing::error!("Store failed: {}", e);
                                    }

                                    tracing::info!(
                                        "🎉 Node {} FINALIZED block at height {} in {}ms | hash: {:02x}{:02x}{:02x}{:02x}",
                                        config.node_id, block.header.height, elapsed.as_millis(),
                                        block.hash()[0], block.hash()[1], block.hash()[2], block.hash()[3],
                                    );
                                    tracing::info!(
                                        "📊 Node {} metrics: msgs_recv={}, msgs_sent={}, rejected={}, finalized={}",
                                        config.node_id,
                                        metrics.messages_received.load(Ordering::Relaxed),
                                        metrics.messages_sent.load(Ordering::Relaxed),
                                        metrics.invalid_signatures_rejected.load(Ordering::Relaxed),
                                        metrics.blocks_finalized.load(Ordering::Relaxed),
                                    );
                                    return;
                                }
                                Err(e) => tracing::error!("T5 failed: {:?}", e),
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!("Node {} rejected COMMIT: {:?}", config.node_id, e);
                        metrics.invalid_signatures_rejected.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }

            ConsensusMessage::ViewChange { new_view, validator, signature, .. } => {
                if sm.state() != State::ViewChange { continue; }
                match sm.add_view_change_vote(validator, signature, new_view, crypto.as_ref()) {
                    Ok(_) => {
                        if sm.has_view_change_quorum() {
                            let _ = sm.transition_t7_quorum_view_changes();
                            tracing::info!("Node {} VIEW_CHANGE quorum → LEADER_ELECTION", config.node_id);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("Node {} rejected VIEW_CHANGE: {:?}", config.node_id, e);
                        metrics.invalid_signatures_rejected.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }

            ConsensusMessage::ModeTransitionVote { .. } => {}
        }
    }
}

/// Send a PREPARE vote and broadcast it.
fn send_prepare(
    sm: &mut ConsensusStateMachine,
    crypto: &RealCrypto,
    network: &GrpcNetwork,
    local_id: &ValidatorId,
    block_hash: [u8; 32],
    malicious: bool,
    metrics: &Metrics,
) {
    let signable = ConsensusMessage::Prepare {
        height: 0, view: 0, block_hash,
        validator: local_id.clone(),
        signature: DilithiumSignature(vec![]),
    }.signable_bytes();

    let sig = if malicious {
        DilithiumSignature(vec![0xFF; 32])
    } else {
        crypto.dilithium_sign(&signable)
    };

    // Add our own vote to the state machine
    let _ = sm.add_prepare_vote(local_id.clone(), sig.clone(), 0, 0, block_hash, crypto);

    network.broadcast(ConsensusMessage::Prepare {
        height: 0, view: 0, block_hash,
        validator: local_id.clone(), signature: sig,
    });
    metrics.messages_sent.fetch_add(1, Ordering::Relaxed);
}

/// Send a COMMIT vote and broadcast it.
fn send_commit(
    sm: &mut ConsensusStateMachine,
    crypto: &RealCrypto,
    network: &GrpcNetwork,
    local_id: &ValidatorId,
    height: u64,
    view: u64,
    block_hash: [u8; 32],
    malicious: bool,
    metrics: &Metrics,
) {
    let signable = ConsensusMessage::Commit {
        height, view, block_hash,
        validator: local_id.clone(),
        signature: DilithiumSignature(vec![]),
    }.signable_bytes();

    let sig = if malicious {
        DilithiumSignature(vec![0xFF; 32])
    } else {
        crypto.dilithium_sign(&signable)
    };

    let _ = sm.add_commit_vote(local_id.clone(), sig.clone(), height, view, block_hash, crypto);

    network.broadcast(ConsensusMessage::Commit {
        height, view, block_hash,
        validator: local_id.clone(), signature: sig,
    });
    metrics.messages_sent.fetch_add(1, Ordering::Relaxed);
}

/// Build a VAIC for the round.
fn build_vaic(
    leader_index: usize,
    crypto: &RealCrypto,
    mode: ConsensusMode,
) -> VerifiableAIInfluenceCertificate {
    let local_id = crypto.local_validator_id();
    let mut signable = Vec::new();
    signable.extend_from_slice(b"VAIC_V1");
    signable.extend_from_slice(&(leader_index as u32).to_be_bytes());
    let signature = crypto.dilithium_sign(&signable);

    VerifiableAIInfluenceCertificate {
        round: 0, view: 0, epoch: 0,
        committee_root: [0u8; 32],
        reputation_root: [0u8; 32],
        vrf_proofs: vec![VrfProof(vec![0u8; 32])],
        alpha_effective: 0.0,
        entropy_computed: 2.0,
        entropy_minimum: 0.0,
        leader_index: leader_index as u32,
        mode,
        zkp_bio_proof: ZeroKnowledgeBiometricProof {
            proof_a: vec![1], proof_b: vec![1], proof_c: vec![1],
            public_timestamp: 1, public_entropy_hash: [0u8; 32],
        },
        signature,
        signer: local_id,
    }
}

/// Build the genesis block.
fn build_genesis_block(
    proposer: &ValidatorId,
    vaic: &VerifiableAIInfluenceCertificate,
    mode: ConsensusMode,
) -> Block {
    Block {
        header: BlockHeader {
            height: 0, round: 0, view: 0,
            parent_hash: [0u8; 32],
            state_root: [0u8; 32],
            transactions_root: [0u8; 32],
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap()
                .as_millis() as u64,
            proposer: proposer.clone(),
            vaic: vaic.clone(),
            mode,
            mode_attestation: None,
        },
        transactions: vec![Transaction { data: b"genesis".to_vec() }],
        commit_certificate: CommitCertificate {
            height: 0, view: 0, block_hash: [0u8; 32], commit_signatures: vec![],
        },
    }
}
