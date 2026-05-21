/**
 * ChronoLattice - Temporal Execution Layer for KAIRON
 * RFC 0001-0008: Reversible Execution, Federation, Governance, Hardware, AI Safety, Economics, OS
 */

// Core Runtime (RFC 0001)
export { ChronoLattice } from './ChronoLattice';
export { ChronoRecorder } from './ChronoRecorder';
export { ChronoReplayer } from './ChronoReplayer';
export { RDA } from './RDA';
export * from './lang';
export * from './Types';

// Branch Management
export { BranchManager } from './BranchManager';

// Nondeterminism Control
export { CapsuleRegistry } from './capsules/CapsuleRegistry';

// Cryptography (RFC 0002)
export { TemporalCrypto } from './crypto/TemporalCrypto';

// Federation (RFC 0002)
export { FederationManager } from './federation/FederationManager';
export { TranscriptManager } from './federation/TranscriptManager';

// Governance (RFC 0004)
export { TemporalPolicyEngine, TemporalCapability, type TemporalPrincipal, type TemporalPolicy } from './policies/TemporalPolicyEngine';
export { TemporalAudit, type AuditRecord } from './policies/TemporalAudit';

// Hardware Trust (RFC 0005)
export { HardwareAbstractionLayer, type HardwareAttestation } from './hardware/HardwareAbstractionLayer';
export { TrustedTemporalRoot, type TrustedCheckpoint } from './hardware/TrustedTemporalRoot';

// AI Safety (RFC 0006)
export { AILearningLattice, type LearningDelta } from './ai/AILearningLattice';
export { ModelLineageGraph, type ModelArtifact } from './ai/ModelLineageGraph';

// Economics (RFC 0007)
export { TemporalEconomicsEngine, type CostModel } from './economics/TemporalEconomicsEngine';

// Kernel (RFC 0008)
export { ChronoKernel, type ProcessBlock } from './kernel/ChronoKernel';

// Persistence
export { ChronoDatabase } from './db/ChronoDatabase';
