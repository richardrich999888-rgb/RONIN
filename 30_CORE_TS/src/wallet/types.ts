/**
 * KAIRON Core - Wallet Type Definitions
 * EIP-4337 compatible types for AI agent wallets
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { HLC } from '../types';

/**
 * Wallet roles for permission management
 * Named WalletRole to avoid collision with zkml AgentRole
 */
export enum WalletRole {
    OWNER = 'OWNER',
    OPERATOR = 'OPERATOR',
    SIGNER = 'SIGNER',
    EXECUTOR = 'EXECUTOR',
    VIEWER = 'VIEWER'
}

/**
 * Permission types
 */
export enum Permission {
    // Proof operations
    SUBMIT_THREAT_PROOF = 'SUBMIT_THREAT_PROOF',
    SUBMIT_COMPUTATION_PROOF = 'SUBMIT_COMPUTATION_PROOF',

    // Stake operations
    MANAGE_STAKE = 'MANAGE_STAKE',
    DELEGATE_STAKE = 'DELEGATE_STAKE',

    // Governance operations
    VOTE_IN_GOVERNANCE = 'VOTE_IN_GOVERNANCE',
    PROPOSE_GOVERNANCE_ACTION = 'PROPOSE_GOVERNANCE_ACTION',
    DELEGATE_VOTING_POWER = 'DELEGATE_VOTING_POWER',

    // Quorum operations
    PARTICIPATE_IN_QUORUM = 'PARTICIPATE_IN_QUORUM',

    // Emergency operations
    EMERGENCY_PAUSE = 'EMERGENCY_PAUSE',
    EMERGENCY_WITHDRAW = 'EMERGENCY_WITHDRAW',

    // Administrative
    MANAGE_SIGNERS = 'MANAGE_SIGNERS',
    UPDATE_PERMISSIONS = 'UPDATE_PERMISSIONS',
    UPGRADE_WALLET = 'UPGRADE_WALLET'
}

/**
 * Signature types supported
 */
export enum SignatureType {
    ECDSA_SECP256K1 = 'ECDSA_SECP256K1',
    EDDSA_ED25519 = 'EDDSA_ED25519',
    SCHNORR = 'SCHNORR',
    MULTISIG = 'MULTISIG',
    THRESHOLD = 'THRESHOLD',
    SESSION_KEY = 'SESSION_KEY'
}

/**
 * Key permissions for fine-grained access
 */
export interface KeyPermissions {
    keyId: string;
    canSubmitProofs: boolean;
    canManageStake: boolean;
    canParticipateInGovernance: boolean;
    canParticipateInQuorum: boolean;
    expiresAt?: number;
    usageLimit?: number;
    usageCount: number;
}

/**
 * Signer entry in the wallet
 */
export interface SignerEntry {
    address: string;
    publicKey: string;
    role: WalletRole;
    permissions: KeyPermissions;
    addedAt: number;
    addedBy: string;
    active: boolean;
}

/**
 * User operation (EIP-4337 compatible)
 */
export interface UserOperation {
    sender: string;
    nonce: bigint;
    initCode: Uint8Array;
    callData: Uint8Array;
    callGasLimit: bigint;
    verificationGasLimit: bigint;
    preVerificationGas: bigint;
    maxFeePerGas: bigint;
    maxPriorityFeePerGas: bigint;
    paymasterAndData: Uint8Array;
    signature: Uint8Array;
}

/**
 * Wallet operation result
 */
export interface OperationResult {
    success: boolean;
    operationHash?: string;
    error?: string;
    gasUsed?: bigint;
    timestamp: number;
}

/**
 * Multi-signature configuration
 */
export interface MultiSigConfig {
    /** Required signatures for standard operations */
    threshold: number;
    /** Required signatures for administrative operations */
    adminThreshold: number;
    /** Maximum signers allowed */
    maxSigners: number;
    /** Time lock for admin operations (ms) */
    adminTimeLockMs: number;
}

/**
 * Session key configuration
 */
export interface SessionKeyConfig {
    /** Maximum validity duration (ms) */
    maxValidityMs: number;
    /** Allowed operations */
    allowedPermissions: Permission[];
    /** Rate limit per minute */
    rateLimit: number;
    /** Maximum value per transaction */
    maxValuePerTx?: bigint;
}

/**
 * Gasless sponsor configuration
 */
export interface SponsorConfig {
    /** Sponsor address */
    sponsorAddress: string;
    /** Maximum gas per operation */
    maxGasPerOp: bigint;
    /** Daily gas budget */
    dailyGasBudget: bigint;
    /** Allowed operation types */
    allowedOperations: string[];
}

/**
 * Wallet event types
 */
export enum WalletEventType {
    SIGNER_ADDED = 'SIGNER_ADDED',
    SIGNER_REMOVED = 'SIGNER_REMOVED',
    PERMISSION_GRANTED = 'PERMISSION_GRANTED',
    PERMISSION_REVOKED = 'PERMISSION_REVOKED',
    OPERATION_EXECUTED = 'OPERATION_EXECUTED',
    OPERATION_FAILED = 'OPERATION_FAILED',
    SESSION_KEY_CREATED = 'SESSION_KEY_CREATED',
    SESSION_KEY_REVOKED = 'SESSION_KEY_REVOKED',
    THRESHOLD_CHANGED = 'THRESHOLD_CHANGED'
}

/**
 * Wallet event
 */
export interface WalletEvent {
    id: string;
    type: WalletEventType;
    walletAddress: string;
    initiator: string;
    data: any;
    timestamp: number;
    hlc: HLC;
}

/**
 * Default configurations
 */
export const DEFAULT_MULTISIG_CONFIG: MultiSigConfig = {
    threshold: 2,
    adminThreshold: 3,
    maxSigners: 10,
    adminTimeLockMs: 24 * 60 * 60 * 1000 // 24 hours
};

export const DEFAULT_SESSION_KEY_CONFIG: SessionKeyConfig = {
    maxValidityMs: 24 * 60 * 60 * 1000, // 24 hours
    allowedPermissions: [
        Permission.SUBMIT_THREAT_PROOF,
        Permission.PARTICIPATE_IN_QUORUM
    ],
    rateLimit: 60 // 60 ops per minute
};

/**
 * Role permission mappings
 */
export const ROLE_PERMISSIONS: Map<WalletRole, Permission[]> = new Map([
    [WalletRole.OWNER, Object.values(Permission) as Permission[]],
    [WalletRole.OPERATOR, [
        Permission.SUBMIT_THREAT_PROOF,
        Permission.SUBMIT_COMPUTATION_PROOF,
        Permission.MANAGE_STAKE,
        Permission.VOTE_IN_GOVERNANCE,
        Permission.PARTICIPATE_IN_QUORUM
    ]],
    [WalletRole.SIGNER, [
        Permission.SUBMIT_THREAT_PROOF,
        Permission.PARTICIPATE_IN_QUORUM
    ]],
    [WalletRole.EXECUTOR, [
        Permission.SUBMIT_THREAT_PROOF,
        Permission.SUBMIT_COMPUTATION_PROOF
    ]],
    [WalletRole.VIEWER, []]
]);
