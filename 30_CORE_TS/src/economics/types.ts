/**
 * KAIRON Core - Economics Type Definitions
 * Token economics types based on PoEMC SYNT tokenomics
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

/**
 * Stake entry for an agent
 */
export interface StakeEntry {
    agentId: string;
    amount: bigint;
    lockedUntil: number;
    delegatedTo?: string;
    createdAt: number;
    lastUpdatedAt: number;
}

/**
 * Reward types
 */
export enum RewardType {
    BASE_PROOF = 'BASE_PROOF',
    ACCURACY_BONUS = 'ACCURACY_BONUS',
    SPEED_BONUS = 'SPEED_BONUS',
    UNIQUENESS_BONUS = 'UNIQUENESS_BONUS',
    VALIDATOR_ATTESTATION = 'VALIDATOR_ATTESTATION',
    GOVERNANCE_PARTICIPATION = 'GOVERNANCE_PARTICIPATION'
}

/**
 * Reward entry
 */
export interface RewardEntry {
    id: string;
    agentId: string;
    rewardType: RewardType;
    amount: bigint;
    proofId?: string;
    reason: string;
    createdAt: number;
    paidAt?: number;
}

/**
 * Slashing reason
 */
export enum SlashReason {
    FALSE_POSITIVE = 'FALSE_POSITIVE',
    FALSE_NEGATIVE = 'FALSE_NEGATIVE',
    MALICIOUS_PROOF = 'MALICIOUS_PROOF',
    INACTIVITY = 'INACTIVITY',
    DISPUTE_LOSS = 'DISPUTE_LOSS',
    PROTOCOL_VIOLATION = 'PROTOCOL_VIOLATION'
}

/**
 * Slashing entry
 */
export interface SlashEntry {
    id: string;
    agentId: string;
    reason: SlashReason;
    amount: bigint;
    percentage: number;
    proofId?: string;
    description: string;
    createdAt: number;
    appealDeadline?: number;
    finalized: boolean;
}

/**
 * Task categories for reputation tracking
 */
export enum TaskCategory {
    THREAT_DETECTION = 'THREAT_DETECTION',
    CONSENSUS_VALIDATION = 'CONSENSUS_VALIDATION',
    GOVERNANCE_VOTING = 'GOVERNANCE_VOTING',
    QUORUM_REVIEW = 'QUORUM_REVIEW',
    DISPUTE_RESOLUTION = 'DISPUTE_RESOLUTION'
}

/**
 * Reputation entry with task-specific tracking
 */
export interface ReputationEntry {
    agentId: string;
    overallScore: number;
    categoryScores: Map<TaskCategory, number>;
    categoryLastUpdated: Map<TaskCategory, number>;
    totalProofsSubmitted: number;
    accurateProofs: number;
    falsePositives: number;
    falseNegatives: number;
    slashCount: number;
    createdAt: number;
    lastActiveAt: number;
}

/**
 * Decay configuration per task category
 * Novel claim: Task-type specific decay half-lives
 */
export interface DecayConfig {
    category: TaskCategory;
    /** Half-life in milliseconds */
    halfLifeMs: number;
    /** Minimum score after decay */
    minScore: number;
}

/**
 * Default decay configurations based on PoEMC spec
 */
export const DEFAULT_DECAY_CONFIG: DecayConfig[] = [
    { category: TaskCategory.THREAT_DETECTION, halfLifeMs: 30 * 24 * 60 * 60 * 1000, minScore: 100 }, // 30 days
    { category: TaskCategory.CONSENSUS_VALIDATION, halfLifeMs: 60 * 24 * 60 * 60 * 1000, minScore: 100 }, // 60 days
    { category: TaskCategory.GOVERNANCE_VOTING, halfLifeMs: 90 * 24 * 60 * 60 * 1000, minScore: 100 }, // 90 days
    { category: TaskCategory.QUORUM_REVIEW, halfLifeMs: 45 * 24 * 60 * 60 * 1000, minScore: 100 }, // 45 days
    { category: TaskCategory.DISPUTE_RESOLUTION, halfLifeMs: 120 * 24 * 60 * 60 * 1000, minScore: 100 } // 120 days
];

/**
 * Economics configuration
 */
export interface EconomicsConfig {
    /** Base reward for valid proof (in smallest token unit) */
    baseProofReward: bigint;
    /** Accuracy bonus multiplier */
    accuracyBonusMultiplier: number;
    /** Speed bonus for first N provers */
    speedBonusAmount: bigint;
    /** Number of provers eligible for speed bonus */
    speedBonusEligibleCount: number;
    /** Uniqueness bonus for novel threats */
    uniquenessBonus: bigint;
    /** Validator attestation reward */
    validatorReward: bigint;
    /** False positive slash percentage (0-100) */
    falsePositiveSlashPercent: number;
    /** Malicious proof slash percentage (0-100) */
    maliciousProofSlashPercent: number;
    /** Inactivity period before minor slash (ms) */
    inactivityThresholdMs: number;
    /** Minimum stake to participate */
    minimumStake: bigint;
    /** Lock period for staked tokens (ms) */
    stakeLockPeriodMs: number;
}

export const DEFAULT_ECONOMICS_CONFIG: EconomicsConfig = {
    baseProofReward: BigInt(100),
    accuracyBonusMultiplier: 0.5,
    speedBonusAmount: BigInt(50),
    speedBonusEligibleCount: 3,
    uniquenessBonus: BigInt(200),
    validatorReward: BigInt(20),
    falsePositiveSlashPercent: 10,
    maliciousProofSlashPercent: 70,
    inactivityThresholdMs: 7 * 24 * 60 * 60 * 1000, // 7 days
    minimumStake: BigInt(100),
    stakeLockPeriodMs: 14 * 24 * 60 * 60 * 1000 // 14 days
};
