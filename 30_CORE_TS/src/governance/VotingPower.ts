/**
 * KAIRON Core - VotingPower Calculator
 * Execution-weighted governance voting power
 * 
 * Novel Patent Claim: Voting power = f(stake, reputation, verified_executions)
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { VotingPowerComponents, GovernanceConfig, DEFAULT_GOVERNANCE_CONFIG } from './types';
import { StakingManager } from '../economics/StakingManager';
import { ReputationTracker } from '../economics/ReputationTracker';
import { TaskCategory } from '../economics/types';

/**
 * Agent execution stats for voting power calculation
 */
export interface ExecutionStats {
    verifiedProofs: number;
    totalProofComplexity: number; // Sum of circuit sizes
    averageProofQuality: number; // 0-1
}

/**
 * VotingPower - Computes execution-weighted voting power
 * 
 * Key Innovation: Voting power is not just stake-based.
 * Agents must prove their competence through verified executions.
 */
export class VotingPowerCalculator {
    private executionStats: Map<string, ExecutionStats> = new Map();
    private stakingManager: StakingManager;
    private reputationTracker: ReputationTracker;
    private config: GovernanceConfig;

    constructor(
        stakingManager: StakingManager,
        reputationTracker: ReputationTracker,
        config: Partial<GovernanceConfig> = {}
    ) {
        this.stakingManager = stakingManager;
        this.reputationTracker = reputationTracker;
        this.config = { ...DEFAULT_GOVERNANCE_CONFIG, ...config };
    }

    /**
     * Record a verified execution for an agent
     */
    recordExecution(agentId: string, proofComplexity: number, quality: number): void {
        const stats = this.executionStats.get(agentId) || {
            verifiedProofs: 0,
            totalProofComplexity: 0,
            averageProofQuality: 0
        };

        const totalQuality = stats.averageProofQuality * stats.verifiedProofs + quality;
        stats.verifiedProofs++;
        stats.totalProofComplexity += proofComplexity;
        stats.averageProofQuality = totalQuality / stats.verifiedProofs;

        this.executionStats.set(agentId, stats);
    }

    /**
     * Calculate voting power for an agent
     * 
     * Formula: VP = (Stake * ReputationMultiplier) + ExecutionBonus
     * Where:
     *   - Stake = Raw staked amount
     *   - ReputationMultiplier = 0.5 + (reputation_score / 2000) capped at 2.0
     *   - ExecutionBonus = verified_proofs * proof_quality * 10
     */
    calculateVotingPower(agentId: string): VotingPowerComponents {
        // 1. Get stake
        const stake = this.stakingManager.getTotalStake(agentId);

        // 2. Get reputation multiplier
        const reputation = this.reputationTracker.getReputation(agentId);
        const governanceRep = reputation?.categoryScores.get(TaskCategory.GOVERNANCE_VOTING) || 1000;
        const reputationMultiplier = Math.min(2.0, 0.5 + governanceRep / 2000);

        // 3. Get execution stats
        const stats = this.executionStats.get(agentId) || {
            verifiedProofs: 0,
            totalProofComplexity: 0,
            averageProofQuality: 0
        };

        // 4. Calculate execution bonus
        const proofQualityFactor = stats.averageProofQuality;
        const executionBonus = BigInt(
            Math.floor(stats.verifiedProofs * proofQualityFactor * 10)
        );

        // 5. Calculate stake weight with reputation
        const stakeWeight = stake;
        const adjustedStake = BigInt(
            Math.floor(Number(stake) * reputationMultiplier)
        );

        // 6. Total voting power
        const totalVotingPower = adjustedStake + executionBonus;

        return {
            stakeWeight,
            reputationMultiplier,
            executionBonus,
            proofQualityFactor,
            totalVotingPower
        };
    }

    /**
     * Check if agent meets minimum requirements to vote
     */
    canVote(agentId: string): { canVote: boolean; reason?: string } {
        // Check minimum stake
        const stake = this.stakingManager.getStake(agentId);
        if (!stake || stake.amount < this.config.votingThreshold) {
            return {
                canVote: false,
                reason: `Minimum stake of ${this.config.votingThreshold} required`
            };
        }

        // Check minimum executions
        const stats = this.executionStats.get(agentId);
        if (!stats || stats.verifiedProofs < this.config.minExecutionsToVote) {
            return {
                canVote: false,
                reason: `Minimum ${this.config.minExecutionsToVote} verified proofs required`
            };
        }

        return { canVote: true };
    }

    /**
     * Check if agent can create proposals
     */
    canPropose(agentId: string): { canPropose: boolean; reason?: string } {
        const stake = this.stakingManager.getStake(agentId);
        if (!stake || stake.amount < this.config.proposalThreshold) {
            return {
                canPropose: false,
                reason: `Minimum stake of ${this.config.proposalThreshold} required to propose`
            };
        }

        // Must also be able to vote
        const voteCheck = this.canVote(agentId);
        if (!voteCheck.canVote) {
            return { canPropose: false, reason: voteCheck.reason };
        }

        return { canPropose: true };
    }

    /**
     * Get total voting power in system
     */
    getTotalVotingPower(): bigint {
        let total = BigInt(0);

        for (const stake of this.stakingManager.getAllStakes()) {
            const power = this.calculateVotingPower(stake.agentId);
            total += power.totalVotingPower;
        }

        return total;
    }

    /**
     * Get quorum requirement
     */
    getQuorumRequirement(): bigint {
        const totalPower = this.getTotalVotingPower();
        return (totalPower * BigInt(this.config.quorumPercentage)) / BigInt(100);
    }

    /**
     * Get voting power leaderboard
     */
    getLeaderboard(limit: number = 10): Array<{ agentId: string; power: VotingPowerComponents }> {
        const entries: Array<{ agentId: string; power: VotingPowerComponents }> = [];

        for (const stake of this.stakingManager.getAllStakes()) {
            const power = this.calculateVotingPower(stake.agentId);
            entries.push({ agentId: stake.agentId, power });
        }

        return entries
            .sort((a, b) => Number(b.power.totalVotingPower - a.power.totalVotingPower))
            .slice(0, limit);
    }

    /**
     * Get execution stats for an agent
     */
    getExecutionStats(agentId: string): ExecutionStats | undefined {
        return this.executionStats.get(agentId);
    }
}
