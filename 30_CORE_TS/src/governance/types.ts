/**
 * KAIRON Core - Governance Type Definitions
 * AgentDAO governance types based on PoEMC spec
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

/**
 * Proposal status
 */
export enum ProposalStatus {
    DRAFT = 'DRAFT',
    ACTIVE = 'ACTIVE',
    SUCCEEDED = 'SUCCEEDED',
    DEFEATED = 'DEFEATED',
    QUEUED = 'QUEUED',
    EXECUTED = 'EXECUTED',
    CANCELLED = 'CANCELLED',
    EXPIRED = 'EXPIRED'
}

/**
 * Proposal type
 */
export enum ProposalType {
    PARAMETER_CHANGE = 'PARAMETER_CHANGE',
    PROTOCOL_UPGRADE = 'PROTOCOL_UPGRADE',
    TREASURY_WITHDRAWAL = 'TREASURY_WITHDRAWAL',
    VALIDATOR_COMMITTEE = 'VALIDATOR_COMMITTEE',
    EMERGENCY_ACTION = 'EMERGENCY_ACTION',
    MODEL_REGISTRATION = 'MODEL_REGISTRATION',
    DISPUTE_RESOLUTION = 'DISPUTE_RESOLUTION'
}

/**
 * Vote choice
 */
export enum VoteChoice {
    FOR = 'FOR',
    AGAINST = 'AGAINST',
    ABSTAIN = 'ABSTAIN'
}

/**
 * Proposal entry
 */
export interface Proposal {
    id: string;
    title: string;
    description: string;
    proposalType: ProposalType;
    proposerId: string;
    status: ProposalStatus;

    /** Execution payload (e.g., new parameter values) */
    payload: any;

    /** Voting timestamps */
    createdAt: number;
    votingStartsAt: number;
    votingEndsAt: number;
    executedAt?: number;

    /** Vote tallies */
    forVotes: bigint;
    againstVotes: bigint;
    abstainVotes: bigint;

    /** Quorum requirements */
    quorumRequired: bigint;

    /** Execution delay after passing */
    executionDelayMs: number;
}

/**
 * Vote entry
 */
export interface Vote {
    proposalId: string;
    voterId: string;
    choice: VoteChoice;
    votingPower: bigint;
    timestamp: number;
    reason?: string;
}

/**
 * Voting power components
 * Novel Patent Claim: Execution-weighted governance voting
 */
export interface VotingPowerComponents {
    /** Base stake weight */
    stakeWeight: bigint;
    /** Reputation multiplier (0-2x) */
    reputationMultiplier: number;
    /** Verified execution bonus */
    executionBonus: bigint;
    /** Proof quality factor */
    proofQualityFactor: number;
    /** Final computed voting power */
    totalVotingPower: bigint;
}

/**
 * Validator committee member
 */
export interface CommitteeMember {
    agentId: string;
    joinedAt: number;
    termEndsAt: number;
    votingPower: bigint;
    proposalsVotedOn: number;
    attendanceRate: number;
}

/**
 * Governance configuration
 */
export interface GovernanceConfig {
    /** Minimum stake to create proposal */
    proposalThreshold: bigint;
    /** Minimum stake to vote */
    votingThreshold: bigint;
    /** Voting period duration (ms) */
    votingPeriodMs: number;
    /** Execution delay after passing (ms) */
    executionDelayMs: number;
    /** Quorum percentage (0-100) */
    quorumPercentage: number;
    /** Minimum verified executions to vote */
    minExecutionsToVote: number;
    /** Validator committee size */
    committeeSize: number;
    /** Committee term duration (ms) */
    committeeTermMs: number;
}

export const DEFAULT_GOVERNANCE_CONFIG: GovernanceConfig = {
    proposalThreshold: BigInt(10000),
    votingThreshold: BigInt(100),
    votingPeriodMs: 7 * 24 * 60 * 60 * 1000, // 7 days
    executionDelayMs: 2 * 24 * 60 * 60 * 1000, // 2 days
    quorumPercentage: 10, // 10% of total voting power
    minExecutionsToVote: 5, // Must have 5 verified proofs to vote
    committeeSize: 21,
    committeeTermMs: 90 * 24 * 60 * 60 * 1000 // 90 days
};
