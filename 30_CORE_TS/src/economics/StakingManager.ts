/**
 * KAIRON Core - StakingManager
 * Manages agent staking, delegation, and lock periods
 * 
 * Based on PoEMC SYNT Tokenomics
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { StakeEntry, EconomicsConfig, DEFAULT_ECONOMICS_CONFIG } from './types';

/**
 * Staking events
 */
export interface StakeEvent {
    type: 'STAKE' | 'UNSTAKE' | 'DELEGATE' | 'UNDELEGATE';
    agentId: string;
    amount: bigint;
    timestamp: number;
    txId?: string;
}

/**
 * StakingManager - Handles all staking operations
 */
export class StakingManager {
    private stakes: Map<string, StakeEntry> = new Map();
    private delegations: Map<string, string[]> = new Map(); // delegatee -> delegators[]
    private events: StakeEvent[] = [];
    private config: EconomicsConfig;

    constructor(config: Partial<EconomicsConfig> = {}) {
        this.config = { ...DEFAULT_ECONOMICS_CONFIG, ...config };
    }

    /**
     * Stake tokens for an agent
     */
    stake(agentId: string, amount: bigint): StakeEntry {
        if (amount < this.config.minimumStake) {
            throw new Error(`Minimum stake is ${this.config.minimumStake}`);
        }

        const existing = this.stakes.get(agentId);
        const now = Date.now();

        if (existing) {
            existing.amount += amount;
            existing.lastUpdatedAt = now;
            existing.lockedUntil = now + this.config.stakeLockPeriodMs;
            this.stakes.set(agentId, existing);
            this.recordEvent('STAKE', agentId, amount);
            return existing;
        }

        const entry: StakeEntry = {
            agentId,
            amount,
            lockedUntil: now + this.config.stakeLockPeriodMs,
            createdAt: now,
            lastUpdatedAt: now
        };

        this.stakes.set(agentId, entry);
        this.recordEvent('STAKE', agentId, amount);
        return entry;
    }

    /**
     * Unstake tokens (respects lock period)
     */
    unstake(agentId: string, amount: bigint): { success: boolean; available: bigint; lockedUntil?: number } {
        const entry = this.stakes.get(agentId);
        if (!entry) {
            return { success: false, available: BigInt(0) };
        }

        const now = Date.now();
        if (now < entry.lockedUntil) {
            return {
                success: false,
                available: BigInt(0),
                lockedUntil: entry.lockedUntil
            };
        }

        if (amount > entry.amount) {
            return { success: false, available: entry.amount };
        }

        entry.amount -= amount;
        entry.lastUpdatedAt = now;

        if (entry.amount === BigInt(0)) {
            this.stakes.delete(agentId);
        } else {
            this.stakes.set(agentId, entry);
        }

        this.recordEvent('UNSTAKE', agentId, amount);
        return { success: true, available: entry.amount };
    }

    /**
     * Delegate stake to another agent
     */
    delegate(fromAgentId: string, toAgentId: string): boolean {
        const entry = this.stakes.get(fromAgentId);
        if (!entry) return false;

        entry.delegatedTo = toAgentId;
        entry.lastUpdatedAt = Date.now();
        this.stakes.set(fromAgentId, entry);

        // Track delegations
        const delegators = this.delegations.get(toAgentId) || [];
        if (!delegators.includes(fromAgentId)) {
            delegators.push(fromAgentId);
            this.delegations.set(toAgentId, delegators);
        }

        this.recordEvent('DELEGATE', fromAgentId, entry.amount);
        return true;
    }

    /**
     * Remove delegation
     */
    undelegate(agentId: string): boolean {
        const entry = this.stakes.get(agentId);
        if (!entry || !entry.delegatedTo) return false;

        const delegatee = entry.delegatedTo;
        entry.delegatedTo = undefined;
        entry.lastUpdatedAt = Date.now();
        this.stakes.set(agentId, entry);

        // Remove from delegations tracking
        const delegators = this.delegations.get(delegatee) || [];
        this.delegations.set(delegatee, delegators.filter(d => d !== agentId));

        this.recordEvent('UNDELEGATE', agentId, entry.amount);
        return true;
    }

    /**
     * Get stake for an agent
     */
    getStake(agentId: string): StakeEntry | undefined {
        return this.stakes.get(agentId);
    }

    /**
     * Get total stake including delegations
     */
    getTotalStake(agentId: string): bigint {
        let total = this.stakes.get(agentId)?.amount || BigInt(0);

        // Add delegated stakes
        const delegators = this.delegations.get(agentId) || [];
        for (const delegator of delegators) {
            const delegatorStake = this.stakes.get(delegator);
            if (delegatorStake && delegatorStake.delegatedTo === agentId) {
                total += delegatorStake.amount;
            }
        }

        return total;
    }

    /**
     * Slash stake (called by SlashingEngine)
     */
    slashStake(agentId: string, amount: bigint): bigint {
        const entry = this.stakes.get(agentId);
        if (!entry) return BigInt(0);

        const slashAmount = amount > entry.amount ? entry.amount : amount;
        entry.amount -= slashAmount;
        entry.lastUpdatedAt = Date.now();

        if (entry.amount === BigInt(0)) {
            this.stakes.delete(agentId);
        } else {
            this.stakes.set(agentId, entry);
        }

        return slashAmount;
    }

    /**
     * Check if agent meets minimum stake
     */
    meetsMinimumStake(agentId: string): boolean {
        const stake = this.getStake(agentId);
        return stake !== undefined && stake.amount >= this.config.minimumStake;
    }

    /**
     * Get all stakes
     */
    getAllStakes(): StakeEntry[] {
        return Array.from(this.stakes.values());
    }

    /**
     * Get total staked amount in system
     */
    getTotalStakedAmount(): bigint {
        let total = BigInt(0);
        for (const entry of this.stakes.values()) {
            total += entry.amount;
        }
        return total;
    }

    /**
     * Get staking events history
     */
    getEvents(limit: number = 100): StakeEvent[] {
        return this.events.slice(-limit);
    }

    private recordEvent(type: StakeEvent['type'], agentId: string, amount: bigint): void {
        this.events.push({
            type,
            agentId,
            amount,
            timestamp: Date.now()
        });

        // Keep only last 10000 events
        if (this.events.length > 10000) {
            this.events = this.events.slice(-10000);
        }
    }
}
