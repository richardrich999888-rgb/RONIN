/**
 * KAIRON Core - RewardCalculator
 * Computes rewards based on PoEMC formulas
 * 
 * Reward = BaseReward + (AccuracyBonus × ThreatScore) + SpeedBonus + UniquenessBonus
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    RewardEntry,
    RewardType,
    EconomicsConfig,
    DEFAULT_ECONOMICS_CONFIG
} from './types';

/**
 * Proof context for reward calculation
 */
export interface ProofContext {
    proofId: string;
    agentId: string;
    threatScore: number;
    isAccurate: boolean;
    submissionOrder: number; // 1 = first, 2 = second, etc.
    isUnique: boolean;
    timestamp: number;
}

/**
 * RewardCalculator - Computes and tracks rewards
 */
export class RewardCalculator {
    private rewards: Map<string, RewardEntry> = new Map();
    private rewardsByAgent: Map<string, string[]> = new Map();
    private config: EconomicsConfig;
    private rewardCounter: number = 0;

    constructor(config: Partial<EconomicsConfig> = {}) {
        this.config = { ...DEFAULT_ECONOMICS_CONFIG, ...config };
    }

    /**
     * Calculate reward for a verified proof
     */
    calculateProofReward(context: ProofContext): RewardEntry[] {
        const entries: RewardEntry[] = [];

        // 1. Base reward for valid proof
        entries.push(this.createReward(
            context.agentId,
            RewardType.BASE_PROOF,
            this.config.baseProofReward,
            context.proofId,
            'Valid proof submission'
        ));

        // 2. Accuracy bonus (if proof aligned with consensus)
        if (context.isAccurate) {
            const accuracyBonus = BigInt(
                Math.floor(Number(this.config.baseProofReward) *
                    this.config.accuracyBonusMultiplier *
                    context.threatScore)
            );
            if (accuracyBonus > 0) {
                entries.push(this.createReward(
                    context.agentId,
                    RewardType.ACCURACY_BONUS,
                    accuracyBonus,
                    context.proofId,
                    `Accurate assessment (${(context.threatScore * 100).toFixed(1)}% threat)`
                ));
            }
        }

        // 3. Speed bonus (for first N submitters)
        if (context.submissionOrder <= this.config.speedBonusEligibleCount) {
            entries.push(this.createReward(
                context.agentId,
                RewardType.SPEED_BONUS,
                this.config.speedBonusAmount,
                context.proofId,
                `Speed bonus (${context.submissionOrder}${this.ordinalSuffix(context.submissionOrder)} to submit)`
            ));
        }

        // 4. Uniqueness bonus (for novel threats)
        if (context.isUnique) {
            entries.push(this.createReward(
                context.agentId,
                RewardType.UNIQUENESS_BONUS,
                this.config.uniquenessBonus,
                context.proofId,
                'Novel threat detection'
            ));
        }

        // Store all rewards
        for (const entry of entries) {
            this.rewards.set(entry.id, entry);
            this.indexByAgent(entry.agentId, entry.id);
        }

        return entries;
    }

    /**
     * Calculate validator attestation reward
     */
    calculateValidatorReward(
        agentId: string,
        proofId: string,
        alignedWithConsensus: boolean
    ): RewardEntry | null {
        if (!alignedWithConsensus) return null;

        const entry = this.createReward(
            agentId,
            RewardType.VALIDATOR_ATTESTATION,
            this.config.validatorReward,
            proofId,
            'Validator attestation aligned with consensus'
        );

        this.rewards.set(entry.id, entry);
        this.indexByAgent(agentId, entry.id);
        return entry;
    }

    /**
     * Calculate governance participation reward
     */
    calculateGovernanceReward(agentId: string, proposalId: string): RewardEntry {
        const entry = this.createReward(
            agentId,
            RewardType.GOVERNANCE_PARTICIPATION,
            this.config.validatorReward, // Same as validator reward
            undefined,
            `Governance participation: ${proposalId}`
        );

        this.rewards.set(entry.id, entry);
        this.indexByAgent(agentId, entry.id);
        return entry;
    }

    /**
     * Mark reward as paid
     */
    markPaid(rewardId: string): boolean {
        const entry = this.rewards.get(rewardId);
        if (!entry) return false;

        entry.paidAt = Date.now();
        this.rewards.set(rewardId, entry);
        return true;
    }

    /**
     * Get pending rewards for an agent
     */
    getPendingRewards(agentId: string): RewardEntry[] {
        const ids = this.rewardsByAgent.get(agentId) || [];
        return ids
            .map(id => this.rewards.get(id))
            .filter((r): r is RewardEntry => r !== undefined && !r.paidAt);
    }

    /**
     * Get total pending rewards for an agent
     */
    getTotalPendingRewards(agentId: string): bigint {
        const pending = this.getPendingRewards(agentId);
        return pending.reduce((sum, r) => sum + r.amount, BigInt(0));
    }

    /**
     * Get all rewards for an agent
     */
    getAllRewards(agentId: string): RewardEntry[] {
        const ids = this.rewardsByAgent.get(agentId) || [];
        return ids
            .map(id => this.rewards.get(id))
            .filter((r): r is RewardEntry => r !== undefined);
    }

    /**
     * Get reward statistics
     */
    getStats(): {
        totalRewards: number;
        totalPaid: bigint;
        totalPending: bigint;
        byType: Map<RewardType, bigint>;
    } {
        let totalPaid = BigInt(0);
        let totalPending = BigInt(0);
        const byType = new Map<RewardType, bigint>();

        for (const reward of this.rewards.values()) {
            const current = byType.get(reward.rewardType) || BigInt(0);
            byType.set(reward.rewardType, current + reward.amount);

            if (reward.paidAt) {
                totalPaid += reward.amount;
            } else {
                totalPending += reward.amount;
            }
        }

        return {
            totalRewards: this.rewards.size,
            totalPaid,
            totalPending,
            byType
        };
    }

    // --- Private Methods ---

    private createReward(
        agentId: string,
        rewardType: RewardType,
        amount: bigint,
        proofId: string | undefined,
        reason: string
    ): RewardEntry {
        this.rewardCounter++;
        return {
            id: `reward_${this.rewardCounter}_${Date.now()}`,
            agentId,
            rewardType,
            amount,
            proofId,
            reason,
            createdAt: Date.now()
        };
    }

    private indexByAgent(agentId: string, rewardId: string): void {
        const ids = this.rewardsByAgent.get(agentId) || [];
        ids.push(rewardId);
        this.rewardsByAgent.set(agentId, ids);
    }

    private ordinalSuffix(n: number): string {
        const s = ['th', 'st', 'nd', 'rd'];
        const v = n % 100;
        return s[(v - 20) % 10] || s[v] || s[0];
    }
}
