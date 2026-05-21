//! Hexagonal architecture ports (trait definitions) for AI-QBFT.
//!
//! These traits define the boundary between pure domain logic and external
//! infrastructure. The core crate depends ONLY on these trait definitions.
//! Concrete implementations (adapters) are provided by other crates and
//! injected at startup.
//!
//! ## Port Categories
//!
//! - [`CryptoPort`] — Cryptographic operations: signing, verification, hashing, VRF.
//! - [`NetworkPort`] — Message broadcast and reception.
//! - [`StoragePort`] — Block and state persistence.
//! - [`AIServicePort`] — Communication with the AI reputation service (SLST L-boundary).
//! - [`ClockPort`] — Time source for timeouts (injectable for deterministic testing).

use aiqbft_types::block::Block;
use aiqbft_types::consensus::ConsensusMessage;
use aiqbft_types::crypto::{DilithiumPublicKey, DilithiumSignature, Hash256, VrfOutput, VrfProof};
use aiqbft_types::mode::HealthState;
use aiqbft_types::reputation::ReputationSnapshot;
use aiqbft_types::vaic::ZeroKnowledgeBiometricProof;
use aiqbft_types::validator::ValidatorId;

/// Cryptographic operations port.
///
/// All cryptographic operations used by the consensus engine are defined here.
/// The core crate NEVER imports crypto libraries directly (RULE 7).
pub trait CryptoPort {
    /// Sign a message with Dilithium-3.
    ///
    /// # Arguments
    ///
    /// * `message` - The bytes to sign.
    ///
    /// # Returns
    ///
    /// The Dilithium-3 signature.
    fn dilithium_sign(&self, message: &[u8]) -> DilithiumSignature;

    /// Verify a Dilithium-3 signature.
    ///
    /// # Arguments
    ///
    /// * `public_key` - The signer's public key.
    /// * `message` - The message that was signed.
    /// * `signature` - The signature to verify.
    ///
    /// # Returns
    ///
    /// `true` if the signature is valid, `false` otherwise.
    fn dilithium_verify(
        &self,
        public_key: &DilithiumPublicKey,
        message: &[u8],
        signature: &DilithiumSignature,
    ) -> bool;

    /// Compute a VRF output and proof for a given input seed.
    ///
    /// # Arguments
    ///
    /// * `seed` - The VRF input (typically round || view).
    ///
    /// # Returns
    ///
    /// Tuple of (VRF output, VRF proof).
    fn vrf_compute(&self, seed: &[u8]) -> (VrfOutput, VrfProof);

    /// Verify a VRF proof and recover the output.
    ///
    /// # Arguments
    ///
    /// * `public_key` - The VRF signer's public key.
    /// * `seed` - The VRF input.
    /// * `proof` - The VRF proof to verify.
    ///
    /// # Returns
    ///
    /// `Some(VrfOutput)` if valid, `None` if the proof is invalid.
    fn vrf_verify(
        &self,
        public_key: &DilithiumPublicKey,
        seed: &[u8],
        proof: &VrfProof,
    ) -> Option<VrfOutput>;

    /// Compute SHA-256 hash of the given data.
    ///
    /// # Arguments
    ///
    /// * `data` - The bytes to hash.
    ///
    /// # Returns
    ///
    /// 32-byte SHA-256 digest.
    fn sha256(&self, data: &[u8]) -> Hash256;

    /// Compute Merkle root over a list of leaf values.
    ///
    /// # Arguments
    ///
    /// * `leaves` - Ordered list of leaf byte arrays.
    ///
    /// # Returns
    ///
    /// 32-byte Merkle root.
    fn merkle_root(&self, leaves: &[Vec<u8>]) -> Hash256;

    /// Get this node's validator ID (derived from its public key).
    fn local_validator_id(&self) -> ValidatorId;

    /// Get this node's Dilithium public key.
    fn local_public_key(&self) -> DilithiumPublicKey;

    /// Verify a Zero-Knowledge Proof (Groth16 SNARK) establishing human biometric presence.
    ///
    /// # Arguments
    ///
    /// * `proof` - The Groth16 biometric ZKP to verify.
    ///
    /// # Returns
    ///
    /// `true` if valid, `false` otherwise.
    fn verify_zk_snark(&self, proof: &ZeroKnowledgeBiometricProof) -> bool;
}

/// Network operations port.
///
/// Handles broadcasting consensus messages to other validators
/// and receiving messages from the network.
pub trait NetworkPort {
    /// Broadcast a consensus message to all validators.
    ///
    /// # Arguments
    ///
    /// * `message` - The consensus message to broadcast.
    fn broadcast(&self, message: ConsensusMessage);

    /// Send a consensus message to a specific validator.
    ///
    /// # Arguments
    ///
    /// * `target` - The validator to send to.
    /// * `message` - The consensus message to send.
    fn send_to(&self, target: &ValidatorId, message: ConsensusMessage);
}

/// Storage operations port.
///
/// Handles persisting finalized blocks and consensus state
/// for crash recovery.
pub trait StoragePort {
    /// Persist a finalized block.
    ///
    /// # Arguments
    ///
    /// * `block` - The finalized block to store.
    ///
    /// # Returns
    ///
    /// `Ok(())` on success, `Err` with description on failure.
    fn store_block(&self, block: &Block) -> Result<(), String>;

    /// Load a block by height.
    ///
    /// # Arguments
    ///
    /// * `height` - The block height to load.
    ///
    /// # Returns
    ///
    /// `Some(Block)` if found, `None` if not stored.
    fn load_block(&self, height: u64) -> Option<Block>;

    /// Get the highest stored block height.
    ///
    /// # Returns
    ///
    /// The height of the latest stored block, or `None` if no blocks are stored.
    fn latest_height(&self) -> Option<u64>;
}

/// AI reputation service port (SLST L-boundary).
///
/// This is the ONLY interface through which the consensus engine
/// communicates with the AI service. RULE 1: AI and consensus
/// are separate OS processes. This trait maps to the gRPC interface
/// defined in `ai_service.proto`.
///
/// AI can influence ONLY liveness parameters through this port:
/// - Reputation scores (affect leader selection weight)
/// - Timeout suggestions (bounded by [T_MIN, T_MAX])
///
/// AI CANNOT access through this port:
/// - Quorum thresholds (compile-time const)
/// - Commit messages (not exposed)
/// - Private keys (HSM-encapsulated)
/// - State transition guards (compiled Rust)
pub trait AIServicePort {
    /// Fetch reputation scores for the current epoch.
    ///
    /// # Arguments
    ///
    /// * `epoch` - The epoch to fetch scores for.
    ///
    /// # Returns
    ///
    /// `Ok(ReputationSnapshot)` with committed scores, or `Err` if AI service unavailable.
    fn get_reputation_scores(&self, epoch: u64) -> Result<ReputationSnapshot, String>;

    /// Get AI-suggested timeout for the current view context.
    ///
    /// The returned value is ALWAYS clamped to [timeout_min, timeout_max]
    /// by the caller (consensus engine), never trusted raw.
    ///
    /// # Arguments
    ///
    /// * `round` - Current consensus round.
    /// * `view` - Current view number.
    ///
    /// # Returns
    ///
    /// Suggested timeout duration, or `Err` if AI service unavailable.
    fn suggest_timeout(&self, round: u64, view: u64) -> Result<core::time::Duration, String>;

    /// Check AI service health.
    ///
    /// # Returns
    ///
    /// Current health state of the AI subsystem.
    fn health_check(&self) -> Result<HealthState, String>;
}

/// Clock port for injectable time source.
///
/// Enables deterministic testing by replacing real time with
/// controlled time in test scenarios.
pub trait ClockPort {
    /// Get the current timestamp in milliseconds since Unix epoch.
    fn now_millis(&self) -> u64;

    /// Get the current monotonic instant for timeout measurement.
    fn elapsed_since(&self, start_millis: u64) -> core::time::Duration;
}
