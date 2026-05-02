/**
 * KAIRON Core - zkML Type Definitions
 * Zero-Knowledge Machine Learning Proof Types
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { HLC, Identity } from '../types';

/**
 * Groth16 proof components
 */
export interface Groth16Proof {
    /** pi_a component */
    proofA: Uint8Array;
    /** pi_b component */
    proofB: Uint8Array;
    /** pi_c component */
    proofC: Uint8Array;
}

/**
 * Public inputs for proof verification
 */
export interface PublicInputs {
    /** Hash of the target (e.g., contract, transaction) */
    targetHash: string;
    /** Hash of the ML model used */
    modelHash: string;
    /** Computed threat score (0.0 - 1.0) */
    threatScore: number;
    /** Threat classification enum */
    threatClassification: ThreatClassification;
    /** Timestamp of proof generation */
    timestamp: number;
    /** HLC for causal ordering */
    hlc: HLC;
}

/**
 * Threat classification categories
 */
export enum ThreatClassification {
    BENIGN = 'BENIGN',
    LOW_RISK = 'LOW_RISK',
    MEDIUM_RISK = 'MEDIUM_RISK',
    HIGH_RISK = 'HIGH_RISK',
    CRITICAL = 'CRITICAL',
    MALICIOUS = 'MALICIOUS',
    REENTRANCY = 'REENTRANCY',
    HONEYPOT = 'HONEYPOT',
    PHISHING = 'PHISHING',
    RUGPULL = 'RUGPULL'
}

/**
 * Proof status in the registry
 */
export enum ProofStatus {
    PENDING = 'PENDING',
    VERIFIED = 'VERIFIED',
    REJECTED = 'REJECTED',
    DISPUTED = 'DISPUTED',
    FINALIZED = 'FINALIZED'
}

/**
 * Verification result
 */
export interface VerificationResult {
    isValid: boolean;
    status: ProofStatus;
    verifiedAt: number;
    verifierId?: string;
    errorMessage?: string;
}

/**
 * Prover backend types
 */
export enum ProverBackend {
    /** EZKL - ONNX to Halo2 */
    EZKL = 'EZKL',
    /** Risc Zero zkVM */
    RISC0 = 'RISC0',
    /** Snarkjs Groth16 prover */
    SNARKJS = 'SNARKJS',
    /** Mock prover for testing */
    MOCK = 'MOCK'
}

/**
 * Model commitment for proving model identity
 */
export interface ModelCommitment {
    /** Hash of model weights */
    weightHash: string;
    /** Model architecture identifier */
    architectureId: string;
    /** Version string */
    version: string;
    /** Salt for privacy */
    salt: Uint8Array;
}

/**
 * Agent roles for permission management
 */
export enum AgentRole {
    THREAT_MONITOR = 'THREAT_MONITOR',
    VALIDATOR = 'VALIDATOR',
    PROVER = 'PROVER',
    GOVERNANCE_PARTICIPANT = 'GOVERNANCE_PARTICIPANT'
}

/**
 * Agent profile with reputation
 */
export interface AgentProfile {
    identity: Identity;
    role: AgentRole;
    reputationScore: number;
    stakedAmount: bigint;
    registeredAt: number;
    lastActiveAt: number;
}
