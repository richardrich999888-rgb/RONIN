export const VERSION = '3.0.0';
export const COMPONENT_COUNT = 13; // Added ChronoLattice Temporal Layer

// Core types & Math
export * from './utils/math';

// Novel CRDTs
export * from './crdt/bounded-lww-register';
export * from './crdt/kv-cache-entry';
export * from './crdt/gradient-crdt';
export * from './crdt/spatial-transform';

// Novel Protocols
export * from './crypto/authenticated-hlc';
export * from './protocols/divergence-sync';
export * from './protocols/auth-merge';

// Novel Algorithms
export * from './algorithms/cache-routing';
export * from './algorithms/formation-assignment';

// PoEMC Integration (v2.0)
export * from './zkml';
export * from './economics';
export * from './governance';
export * from './sig';
export * from './wallet';

// ChronoLattice Temporal Layer (v3.0 - RFC 0001-0008)
export * from './temporal';

// Distributed Consensus (Raft)
export * from './consensus';

// Enforcement & Security
export { ExecutionGate, EnforcementPolicy, RateLimitGuardConfig, IdentityGuardConfig } from './enforcement/execution_gate';
export { IdentityGuard } from './enforcement/identity_guard';

// Runtime & Logic
export { CausalLogic } from './runtime/causal_logic';
export { OperationLog, KaironNode, InMemoryPeer, createNode, createConnectedNodes, StateStore } from './runtime';
export type { CausalOperation, OperationType, PeerConnection } from './runtime';

// Hardware Management
export { HardwareManager } from './hardware/hardware_manager';

// Export types explicitly and resolve conflicts
export * from './core/types'; // Foundation types (including HLC Class)

// Export Novel types from './types' but exclude CausalOperation (already exported from runtime) and HLC
export {
    CausalOperation as CausalOperationType, // Renamed to avoid conflict with runtime export
    Value, ScalarValue, TensorValue, ListValue, MapValue, DocumentValue, FunctionValue, CapabilityValue, CausalRefValue, NullValue,
    Expression, BinaryOp, UnaryOp,
    V, E,
    compareHLC as compareHLC_V3,
    createHLC as createHLC_V3
} from './types';
