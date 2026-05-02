/**
 * NOVEL COMPONENT INDEX
 * 
 * This file exports all 7 novel components that form the Build-the-Gaps IP.
 * Each component is documented with NOVELTY claims and PATENT assertions.
 * 
 * @module kairon/novel
 */

// Novel CRDT Types
export * from './crdt/bounded-lww-register';
export * from './crdt/kv-cache-entry';
export * from './crdt/gradient-crdt';
export * from './crdt/spatial-transform';

// Novel Protocols
export * from './crypto/authenticated-hlc';
export * from './protocols/divergence-sync';
export * from './protocols/auth-merge';

/**
 * SUMMARY OF NOVEL COMPONENTS:
 * 
 * 1. Bounded-LWW-Register CRDT
 *    - LWW with physical plausibility constraints
 *    - Rejects implausible updates during merge
 *    - Use: Robotics (ASCP), Digital Twins (DTSF)
 * 
 * 2. KV-Cache-Entry CRDT
 *    - Distributed LLM inference cache
 *    - Prefix-aware merging for shared prompts
 *    - Use: Distributed vLLM, AI infrastructure
 * 
 * 3. Staleness-Bounded Gradient CRDT
 *    - Async federated learning with convergence guarantees
 *    - Weighted merge based on staleness
 *    - Use: Edge ML, privacy-preserving training
 * 
 * 4. Spatial-Transform CRDT
 *    - 3D transforms with SLERP and dead reckoning
 *    - Ownership semantics for grabbed objects
 *    - Use: XR/Spatial computing (MUSCS)
 * 
 * 5. PQC-Authenticated HLC Protocol
 *    - Quantum-resistant causal ordering
 *    - Batch signing for efficiency
 *    - Use: High-security distributed systems
 * 
 * 6. Divergence-Adaptive Sync Protocol
 *    - State-divergence driven sync frequency
 *    - Bandwidth-optimal (sync only when changed)
 *    - Use: IoT, Digital Twins, Gaming
 * 
 * 7. Auth-Before-Merge Protocol
 *    - Cryptographically gated CRDT merge
 *    - PQC signatures + access control
 *    - Use: Secure collaboration, Enterprise CRDTs
 */

/**
 * PATENT FILING READINESS:
 * 
 * Phase 1 (Weeks 1-8): KV Cache, PQC-HLC, Bounded-LWW
 * Phase 2 (Weeks 9-16): Gradient CRDT, Divergence Sync, Auth-Merge
 * Phase 3 (Weeks 17-24): Spatial Transform, Integrations
 * 
 * Total: 9 patent families, 23 independent claims, 42 dependent claims
 */
