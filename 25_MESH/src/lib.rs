//! MESH - IoT Swarm Intelligence Framework
//!
//! Layer 5 of the KAIRON Multi-Paradigm Framework
//!
//! MESH provides secure, coordinated IoT swarms that can operate autonomously
//! while remaining governable and secure against compromise.
//!
//! ## Novel Components
//!
//! - **Swarm Consensus Protocol (SCP)**: BFT consensus for IoT swarms
//! - **Secure Device Attestation (SDA)**: Hardware-rooted identities
//! - **Emergent Behavior Governor (EBG)**: Swarm behavior bounds
//!
//! ## CRI 2025 Compliance
//!
//! Technical Effect: Byzantine-fault-tolerant coordination for IoT
//! Physical Components: TPM/TEE hardware, mesh radios
//! Standards: IEC 62443 (Industrial Cybersecurity)
//!
//! Copyright © 2025-2026 VANIAN TECHNOLOGIES PRIVATE LIMITED
//! Patent Pending

pub mod consensus;
pub mod attestation;
pub mod emergent;
pub mod types;
pub mod tpm;

pub use consensus::SwarmConsensusProtocol;
pub use attestation::SecureDeviceAttestation;
pub use emergent::EmergentBehaviorGovernor;
pub use types::*;

/// MESH Layer Version
pub const VERSION: &str = "1.0.0";

/// Layer identifier for cross-layer communication  
pub const LAYER_ID: u8 = 5;

/// Create a new MESH runtime with default configuration
pub fn create_runtime() -> MeshRuntime {
    MeshRuntime::new(MeshConfig::default())
}

/// MESH Runtime - orchestrates all IoT swarm components
pub struct MeshRuntime {
    pub consensus: SwarmConsensusProtocol,
    pub attestation: SecureDeviceAttestation,
    pub emergent: EmergentBehaviorGovernor,
    config: MeshConfig,
}

/// Configuration for MESH runtime
#[derive(Clone, Debug)]
pub struct MeshConfig {
    /// Number of devices in swarm
    pub swarm_size: usize,
    /// Byzantine fault tolerance (f = nodes that can be faulty)
    pub fault_tolerance: usize,
    /// Enable hardware attestation
    pub hardware_attestation: bool,
    /// Enable emergent behavior detection
    pub emergent_detection: bool,
    /// Energy-aware mode
    pub energy_aware: bool,
    /// Maximum collective action size
    pub max_collective_size: usize,
}

impl Default for MeshConfig {
    fn default() -> Self {
        Self {
            swarm_size: 100,
            fault_tolerance: 33, // Can tolerate f < n/3 Byzantine nodes
            hardware_attestation: true,
            emergent_detection: true,
            energy_aware: true,
            max_collective_size: 50,
        }
    }
}

impl MeshRuntime {
    /// Create a new MESH runtime
    pub fn new(config: MeshConfig) -> Self {
        Self {
            consensus: SwarmConsensusProtocol::new(&config),
            attestation: SecureDeviceAttestation::new(&config),
            emergent: EmergentBehaviorGovernor::new(&config),
            config,
        }
    }

    /// Register a new device to the swarm
    pub fn register_device(&mut self, device: DeviceInfo) -> Result<DeviceId, MeshError> {
        // Verify device attestation
        if self.config.hardware_attestation {
            self.attestation.attest(&device)?;
        }

        // Add to consensus group
        self.consensus.add_participant(device.id.clone())?;

        Ok(device.id)
    }

    /// Propose a collective action to the swarm
    ///
    /// PATENT CLAIM: Collective action proposal with BFT consensus
    pub fn propose_collective_action(
        &mut self,
        action: CollectiveAction,
    ) -> Result<ProposalId, MeshError> {
        // Check action size against limits
        if action.participating_devices.len() > self.config.max_collective_size {
            return Err(MeshError::ActionTooLarge);
        }

        // Check for emergent behavior risks
        if self.config.emergent_detection {
            let behavior = self.emergent.analyze_action(&action)?;
            if !behavior.is_safe {
                return Err(MeshError::EmergentRiskDetected(behavior.description));
            }
        }

        // Propose through consensus
        let proposal_id = self.consensus.propose(action)?;

        Ok(proposal_id)
    }

    /// Check consensus result
    pub fn check_consensus(&self, proposal_id: ProposalId) -> ConsensusStatus {
        self.consensus.get_status(proposal_id)
    }

    /// Quarantine a compromised device
    pub fn quarantine_device(&mut self, device_id: DeviceId) -> Result<(), MeshError> {
        self.attestation.quarantine(device_id.clone())?;
        self.consensus.remove_participant(device_id)?;
        Ok(())
    }

    /// Get swarm health status
    pub fn get_swarm_health(&self) -> SwarmHealth {
        SwarmHealth {
            total_devices: self.consensus.participant_count(),
            healthy_devices: self.attestation.healthy_device_count(),
            quarantined_devices: self.attestation.quarantined_count(),
            consensus_round: self.consensus.current_round(),
            emergent_risk_level: self.emergent.current_risk_level(),
        }
    }
}

/// Device information
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub device_type: DeviceType,
    pub capabilities: Vec<String>,
    pub attestation_key: Vec<u8>,
}

/// Device identifier
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeviceId(pub String);

/// Types of IoT devices
#[derive(Clone, Debug)]
pub enum DeviceType {
    Sensor,
    Actuator,
    Gateway,
    Controller,
    Hybrid,
    Unknown,
}

/// Collective action for swarm
#[derive(Clone, Debug)]
pub struct CollectiveAction {
    pub id: u64,
    pub action_type: CollectiveActionType,
    pub participating_devices: Vec<DeviceId>,
    pub parameters: Vec<u8>,
}

/// Types of collective actions
#[derive(Clone, Debug)]
pub enum CollectiveActionType {
    /// Coordinated sensing
    CoordinatedSense,
    /// Coordinated actuation
    CoordinatedActuate,
    /// Formation change
    FormationChange,
    /// Collective broadcast
    Broadcast,
    /// Leader election
    ElectLeader,
    /// Custom action
    Custom(String),
}

/// Proposal identifier
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProposalId(pub u64);

/// Consensus status
#[derive(Clone, Debug)]
pub enum ConsensusStatus {
    Pending,
    Accepted,
    Rejected,
    Timeout,
}

/// Swarm health metrics
#[derive(Clone, Debug)]
pub struct SwarmHealth {
    pub total_devices: usize,
    pub healthy_devices: usize,
    pub quarantined_devices: usize,
    pub consensus_round: u64,
    pub emergent_risk_level: f64,
}

/// MESH errors
#[derive(Clone, Debug)]
pub enum MeshError {
    /// Device attestation failed
    AttestationFailed(String),
    /// Consensus error
    ConsensusError(String),
    /// Action too large for swarm
    ActionTooLarge,
    /// Emergent risk detected
    EmergentRiskDetected(String),
    /// Device not found
    DeviceNotFound,
    /// Quarantine failed
    QuarantineFailed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_device(id: &str) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId(id.to_string()),
            device_type: DeviceType::Sensor,
            capabilities: vec!["temperature".into()],
            attestation_key: vec![0u8; 32],
        }
    }

    #[test]
    fn test_mesh_runtime_creation() {
        let runtime = create_runtime();
        assert_eq!(runtime.config.swarm_size, 100);
        assert!(runtime.config.hardware_attestation);
    }

    #[test]
    fn test_register_device() {
        let mut runtime = create_runtime();
        let device = create_test_device("device_001");
        
        let result = runtime.register_device(device);
        assert!(result.is_ok());
    }

    #[test]
    fn test_swarm_health() {
        let runtime = create_runtime();
        let health = runtime.get_swarm_health();
        
        assert_eq!(health.quarantined_devices, 0);
        assert!(health.emergent_risk_level >= 0.0);
    }
}
