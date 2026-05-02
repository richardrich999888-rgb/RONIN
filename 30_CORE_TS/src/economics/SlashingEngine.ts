/**
 * KAIRON Core - SlashingEngine
 * Enforces penalties for protocol violations
 * 
 * Based on PoEMC slashing conditions
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    SlashEntry,
    SlashReason,
    EconomicsConfig,
    DEFAULT_ECONOMICS_CONFIG
} from './types';
import { StakingManager } from './StakingManager';

/**
 * Slashing context
 */
export interface SlashContext {
    agentId: string;
    reason: SlashReason;
    proofId?: string;
    threatScore?: number;
    description: string;
}

/**
 * SlashingEngine - Handles all slashing operations
 */
export class SlashingEngine {
    private slashes: Map<string, SlashEntry> = new Map();
    private slashesByAgent: Map<string, string[]> = new Map();
    private stakingManager: StakingManager;
    private config: EconomicsConfig;
    private slashCounter: number = 0;

    constructor(stakingManager: StakingManager, config: Partial<EconomicsConfig> = {}) {
        this.stakingManager = stakingManager;
        this.config = { ...DEFAULT_ECONOMICS_CONFIG, ...config };
    }

    /**
     * Execute a slash
     */
    slash(context: SlashContext): SlashEntry {
        const stake = this.stakingManager.getStake(context.agentId);
        if (!stake) {
            throw new Error('Agent has no stake to slash');
        }

        const percentage = this.getSlashPercentage(context.reason, context.threatScore);
        const amount = (stake.amount * BigInt(percentage)) / BigInt(100);

        // Execute the slash
        const slashedAmount = this.stakingManager.slashStake(context.agentId, amount);

        // Create slash entry
        this.slashCounter++;
        const entry: SlashEntry = {
            id: `slash_${this.slashCounter}_${Date.now()}`,
            agentId: context.agentId,
            reason: context.reason,
            amount: slashedAmount,
            percentage,
            proofId: context.proofId,
            description: context.description,
            createdAt: Date.now(),
            appealDeadline: this.canAppeal(context.reason)
                ? Date.now() + 7 * 24 * 60 * 60 * 1000 // 7 days
                : undefined,
            finalized: !this.canAppeal(context.reason)
        };

        this.slashes.set(entry.id, entry);
        this.indexByAgent(context.agentId, entry.id);

        console.log(`[SlashingEngine] Slashed ${context.agentId}: ${slashedAmount} (${percentage}%) for ${context.reason}`);

        return entry;
    }

    /**
     * Slash for false positive
     */
    slashFalsePositive(agentId: string, proofId: string, threatScore: number): SlashEntry {
        return this.slash({
            agentId,
            reason: SlashReason.FALSE_POSITIVE,
            proofId,
            threatScore,
            description: `False positive threat assessment with score ${threatScore}`
        });
    }

    /**
     * Slash for malicious proof
     */
    slashMaliciousProof(agentId: string, proofId: string, details: string): SlashEntry {
        return this.slash({
            agentId,
            reason: SlashReason.MALICIOUS_PROOF,
            proofId,
            description: `Malicious proof submission: ${details}`
        });
    }

    /**
     * Slash for inactivity
     */
    slashInactivity(agentId: string): SlashEntry {
        return this.slash({
            agentId,
            reason: SlashReason.INACTIVITY,
            description: `Inactivity exceeding ${this.config.inactivityThresholdMs / (24 * 60 * 60 * 1000)} days`
        });
    }

    /**
     * Appeal a slash (within appeal window)
     */
    appeal(slashId: string, reason: string): boolean {
        const entry = this.slashes.get(slashId);
        if (!entry) return false;

        if (entry.finalized) {
            throw new Error('Slash is already finalized');
        }

        if (!entry.appealDeadline || Date.now() > entry.appealDeadline) {
            throw new Error('Appeal deadline has passed');
        }

        // Mark as disputed (would go to DAO for resolution)
        console.log(`[SlashingEngine] Appeal filed for ${slashId}: ${reason}`);
        return true;
    }

    /**
     * Finalize a pending slash (after appeal window)
     */
    finalize(slashId: string): boolean {
        const entry = this.slashes.get(slashId);
        if (!entry) return false;

        if (entry.finalized) return true;

        if (entry.appealDeadline && Date.now() < entry.appealDeadline) {
            return false; // Still within appeal window
        }

        entry.finalized = true;
        this.slashes.set(slashId, entry);
        return true;
    }

    /**
     * Get slash history for an agent
     */
    getSlashHistory(agentId: string): SlashEntry[] {
        const ids = this.slashesByAgent.get(agentId) || [];
        return ids
            .map(id => this.slashes.get(id))
            .filter((s): s is SlashEntry => s !== undefined);
    }

    /**
     * Get total slashed amount for an agent
     */
    getTotalSlashed(agentId: string): bigint {
        const history = this.getSlashHistory(agentId);
        return history.reduce((sum, s) => sum + s.amount, BigInt(0));
    }

    /**
     * Get slashing statistics
     */
    getStats(): {
        totalSlashes: number;
        totalSlashedAmount: bigint;
        byReason: Map<SlashReason, number>;
    } {
        const byReason = new Map<SlashReason, number>();
        let totalSlashedAmount = BigInt(0);

        for (const slash of this.slashes.values()) {
            totalSlashedAmount += slash.amount;
            const count = byReason.get(slash.reason) || 0;
            byReason.set(slash.reason, count + 1);
        }

        return {
            totalSlashes: this.slashes.size,
            totalSlashedAmount,
            byReason
        };
    }

    // --- Private Methods ---

    private getSlashPercentage(reason: SlashReason, threatScore?: number): number {
        switch (reason) {
            case SlashReason.MALICIOUS_PROOF:
                return this.config.maliciousProofSlashPercent; // 70%
            case SlashReason.FALSE_POSITIVE:
                // Scale with threat score (higher threat = higher slash)
                const base = this.config.falsePositiveSlashPercent; // 10%
                const multiplier = threatScore ? threatScore : 0.5;
                return Math.min(50, Math.floor(base * (1 + multiplier)));
            case SlashReason.FALSE_NEGATIVE:
                return 5; // Lower penalty
            case SlashReason.INACTIVITY:
                return 1; // Minor penalty
            case SlashReason.DISPUTE_LOSS:
                return 15;
            case SlashReason.PROTOCOL_VIOLATION:
                return 25;
            default:
                return 5;
        }
    }

    private canAppeal(reason: SlashReason): boolean {
        // Malicious proofs cannot be appealed
        return reason !== SlashReason.MALICIOUS_PROOF;
    }

    private indexByAgent(agentId: string, slashId: string): void {
        const ids = this.slashesByAgent.get(agentId) || [];
        ids.push(slashId);
        this.slashesByAgent.set(agentId, ids);
    }
}
