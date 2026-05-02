//! AI entity identity types for PRISM AMIS mechanism.
//!
//! Establishes cryptographic identity for AI models, agents, and robotic systems.
//! Every AI entity gets a Dilithium-3 keypair and a Model Lineage Tree.

use crate::crypto::{DilithiumPublicKey, DilithiumSignature, Hash256};
use crate::lineage::MerkleProof;

/// Type of AI entity in the PRISM identity system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntityType {
    /// Large Language Model (GPT, LLaMA, Claude, etc.)
    LargeLanguageModel,
    /// Image generation model (Stable Diffusion, DALL-E, Midjourney)
    ImageGenerationModel,
    /// Video generation model (Sora, Runway, etc.)
    VideoGenerationModel,
    /// Audio generation model (TTS, voice cloning)
    AudioGenerationModel,
    /// Multi-modal model (GPT-4V, Gemini, etc.)
    MultiModalModel,
    /// Autonomous AI agent
    AutonomousAgent,
    /// Physical robotic system
    RoboticSystem,
    /// Human using AI-assisted tool (Photoshop AI, Copilot)
    HumanWithTool,
    /// Physical camera sensor
    Camera,
    /// Physical audio sensor (microphone)
    Microphone,
    /// Automated content pipeline (multiple models chained)
    Pipeline,
}

impl EntityType {
    /// Returns true if this entity type is an AI system (not a physical sensor or human).
    pub fn is_ai(&self) -> bool {
        matches!(
            self,
            Self::LargeLanguageModel
                | Self::ImageGenerationModel
                | Self::VideoGenerationModel
                | Self::AudioGenerationModel
                | Self::MultiModalModel
                | Self::AutonomousAgent
                | Self::RoboticSystem
                | Self::Pipeline
        )
    }

    /// Returns the type tag byte for canonical serialization.
    pub fn type_tag(&self) -> u8 {
        match self {
            Self::LargeLanguageModel => 0x00,
            Self::ImageGenerationModel => 0x01,
            Self::VideoGenerationModel => 0x02,
            Self::AudioGenerationModel => 0x03,
            Self::MultiModalModel => 0x04,
            Self::AutonomousAgent => 0x05,
            Self::RoboticSystem => 0x06,
            Self::HumanWithTool => 0x07,
            Self::Camera => 0x08,
            Self::Microphone => 0x09,
            Self::Pipeline => 0x0A,
        }
    }
}

/// Unique identifier for an AI entity. Derived from the SHA3-256 hash of its public key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EntityId(pub Vec<u8>);

impl EntityId {
    /// The "none" entity ID — used for base models with no parent.
    pub const NONE: Self = Self(Vec::new());

    /// Creates an entity ID from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Returns the raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Returns true if this is the "none" entity ID.
    pub fn is_none(&self) -> bool {
        self.0.is_empty()
    }
}

/// Capability that an AI entity can perform.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    /// Can generate text
    TextGeneration,
    /// Can generate images
    ImageGeneration,
    /// Can generate video
    VideoGeneration,
    /// Can generate audio/speech
    AudioGeneration,
    /// Can perform code generation
    CodeGeneration,
    /// Can perform reasoning/analysis
    Reasoning,
    /// Can take physical actions (robotics)
    PhysicalAction,
    /// Can send communications (email, messages)
    Communication,
    /// Custom capability with description
    Custom(String),
}

impl Capability {
    /// Serializes capabilities to canonical bytes.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        match self {
            Self::TextGeneration => vec![0x00],
            Self::ImageGeneration => vec![0x01],
            Self::VideoGeneration => vec![0x02],
            Self::AudioGeneration => vec![0x03],
            Self::CodeGeneration => vec![0x04],
            Self::Reasoning => vec![0x05],
            Self::PhysicalAction => vec![0x06],
            Self::Communication => vec![0x07],
            Self::Custom(s) => {
                let mut buf = vec![0xFF];
                buf.extend_from_slice(&(s.len() as u32).to_be_bytes());
                buf.extend_from_slice(s.as_bytes());
                buf
            }
        }
    }
}

/// Authorization from a human for an AI entity to operate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authorization {
    /// Identifier of the human authorizer
    pub authorizer: Vec<u8>,
    /// Scope of authorization (what the entity is allowed to do)
    pub scope: Vec<u8>,
    /// When authorization was granted (milliseconds since epoch)
    pub timestamp: u64,
    /// Signature over the authorization by the authorizer
    pub signature: DilithiumSignature,
}

impl Authorization {
    /// Serializes the authorization to canonical bytes for signing.
    ///
    /// Format: authorizer_len (u32 BE) || authorizer || scope_len (u32 BE) || scope || timestamp (u64 BE)
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&(self.authorizer.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.authorizer);
        buf.extend_from_slice(&(self.scope.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.scope);
        buf.extend_from_slice(&self.timestamp.to_be_bytes());
        buf
    }
}

/// Cryptographic identity for an AI entity (model, agent, robot).
///
/// Every AI entity in PRISM has one of these. It binds together:
/// - The entity's PQC signing key (Dilithium-3)
/// - Its model lineage (Merkle root of training history)
/// - Authorization chain (human who authorized it)
/// - Capability declarations
#[derive(Clone, Debug, PartialEq)]
pub struct AIEntityIdentity {
    /// Unique identifier (derived from public key hash)
    pub entity_id: EntityId,
    /// Type of AI entity
    pub entity_type: EntityType,
    /// Dilithium-3 public key for signature verification
    pub dilithium_pk: DilithiumPublicKey,
    /// Merkle root of the Model Lineage Tree
    pub model_lineage_root: Hash256,
    /// Parent entity ID (if fine-tuned/derived from another model)
    pub parent_entity: Option<EntityId>,
    /// Declared capabilities of this entity
    pub capabilities: Vec<Capability>,
    /// Authorization chain — human authorizations
    pub authorization_chain: Vec<Authorization>,
    /// When this identity was created (milliseconds since epoch)
    pub created_at: u64,
    /// Self-signed identity certificate
    pub signature: DilithiumSignature,
    /// Signed by parent/creator entity
    pub issuer_signature: DilithiumSignature,
    /// Whether this identity has been revoked
    pub revoked: bool,
}

impl AIEntityIdentity {
    /// Returns true if this entity has been revoked.
    pub fn is_revoked(&self) -> bool {
        self.revoked
    }

    /// Serializes the identity to canonical bytes for signing.
    ///
    /// Includes all fields EXCEPT the signature fields themselves.
    /// Format: entity_id_len || entity_id || entity_type_tag || pk_len || pk
    ///         || lineage_root || parent (0x00 or 0x01+id) || capabilities
    ///         || auth_chain || created_at || revoked_byte
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Entity ID
        buf.extend_from_slice(&(self.entity_id.0.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.entity_id.0);

        // Entity type
        buf.push(self.entity_type.type_tag());

        // Public key
        buf.extend_from_slice(&(self.dilithium_pk.0.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.dilithium_pk.0);

        // Lineage root
        buf.extend_from_slice(&self.model_lineage_root);

        // Parent entity (optional)
        match &self.parent_entity {
            None => buf.push(0x00),
            Some(parent) => {
                buf.push(0x01);
                buf.extend_from_slice(&(parent.0.len() as u32).to_be_bytes());
                buf.extend_from_slice(&parent.0);
            }
        }

        // Capabilities count + each capability
        buf.extend_from_slice(&(self.capabilities.len() as u32).to_be_bytes());
        for cap in &self.capabilities {
            let cap_bytes = cap.canonical_bytes();
            buf.extend_from_slice(&(cap_bytes.len() as u32).to_be_bytes());
            buf.extend_from_slice(&cap_bytes);
        }

        // Authorization chain count + each auth
        buf.extend_from_slice(&(self.authorization_chain.len() as u32).to_be_bytes());
        for auth in &self.authorization_chain {
            let auth_bytes = auth.canonical_bytes();
            buf.extend_from_slice(&(auth_bytes.len() as u32).to_be_bytes());
            buf.extend_from_slice(&auth_bytes);
        }

        // Created at
        buf.extend_from_slice(&self.created_at.to_be_bytes());

        // Revoked
        buf.push(if self.revoked { 0x01 } else { 0x00 });

        buf
    }
}

/// Parameters used during AI inference/generation.
///
/// Hashed (not stored directly) in SignedOutput for privacy.
#[derive(Clone, Debug, PartialEq)]
pub struct InferenceParams {
    /// Model identifier string
    pub model_id: String,
    /// Random seed used for generation
    pub seed: u64,
    /// Temperature parameter
    pub temperature: f64,
    /// Top-p (nucleus) sampling parameter
    pub top_p: Option<f64>,
    /// Maximum output tokens/pixels/frames
    pub max_output_size: Option<u64>,
    /// Additional model-specific parameters (serialized as key-value pairs)
    pub extra_params: Vec<(String, String)>,
}

impl InferenceParams {
    /// Serializes to canonical bytes for hashing.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Model ID
        buf.extend_from_slice(&(self.model_id.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.model_id.as_bytes());

        // Seed
        buf.extend_from_slice(&self.seed.to_be_bytes());

        // Temperature (IEEE754 BE)
        buf.extend_from_slice(&self.temperature.to_be_bytes());

        // Top-p (optional)
        match self.top_p {
            None => buf.push(0x00),
            Some(val) => {
                buf.push(0x01);
                buf.extend_from_slice(&val.to_be_bytes());
            }
        }

        // Max output size (optional)
        match self.max_output_size {
            None => buf.push(0x00),
            Some(val) => {
                buf.push(0x01);
                buf.extend_from_slice(&val.to_be_bytes());
            }
        }

        // Extra params count + key-value pairs
        buf.extend_from_slice(&(self.extra_params.len() as u32).to_be_bytes());
        for (k, v) in &self.extra_params {
            buf.extend_from_slice(&(k.len() as u32).to_be_bytes());
            buf.extend_from_slice(k.as_bytes());
            buf.extend_from_slice(&(v.len() as u32).to_be_bytes());
            buf.extend_from_slice(v.as_bytes());
        }

        buf
    }
}

/// Signed output from an AI entity — proves WHAT was produced by WHOM.
///
/// Every AI-generated output carries one of these. It binds the content hash
/// to the entity identity, inference parameters, CAPE certificate, and lineage proof.
#[derive(Clone, Debug, PartialEq)]
pub struct SignedOutput {
    /// SHA3-256 hash of the content
    pub content_hash: Hash256,
    /// Which entity produced this
    pub entity_id: EntityId,
    /// Type of entity
    pub entity_type: EntityType,
    /// Hash of inference parameters (privacy: params not stored directly)
    pub inference_params_hash: Hash256,
    /// CAPE content provenance certificate
    pub provenance_cert_hash: Hash256,
    /// Merkle proof of model lineage
    pub lineage_proof: MerkleProof,
    /// Proof of human authorization (optional)
    pub authorization_proof: Option<Authorization>,
    /// Dilithium-3 signature over this output
    pub signature: DilithiumSignature,
}

impl SignedOutput {
    /// Serializes to canonical bytes for signing.
    ///
    /// Includes all fields except the signature itself.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Content hash
        buf.extend_from_slice(&self.content_hash);

        // Entity ID
        buf.extend_from_slice(&(self.entity_id.0.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.entity_id.0);

        // Entity type
        buf.push(self.entity_type.type_tag());

        // Inference params hash
        buf.extend_from_slice(&self.inference_params_hash);

        // Provenance cert hash
        buf.extend_from_slice(&self.provenance_cert_hash);

        // Lineage proof leaf index
        buf.extend_from_slice(&(self.lineage_proof.leaf_index as u32).to_be_bytes());

        // Lineage proof root
        buf.extend_from_slice(&self.lineage_proof.root);

        // Authorization proof (optional)
        match &self.authorization_proof {
            None => buf.push(0x00),
            Some(auth) => {
                buf.push(0x01);
                let auth_bytes = auth.canonical_bytes();
                buf.extend_from_slice(&(auth_bytes.len() as u32).to_be_bytes());
                buf.extend_from_slice(&auth_bytes);
            }
        }

        buf
    }
}
