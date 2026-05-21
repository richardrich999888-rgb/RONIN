/**
 * KAIRON Core - ReputationTracker
 * Task-specific reputation tracking with configurable decay half-lives
 * 
 * Novel Patent Claim: Task-type specific reputation decay half-lives
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    ReputationEntry,
    TaskCategory,
    DecayConfig,
    DEFAULT_DECAY_CONFIG
} from './types';

/**
 * Reputation update event
 */
export interface ReputationUpdate {
    agentId: string;
    category: TaskCategory;
    delta: number;
    reason: string;
    timestamp: number;
}

/**
 * ReputationTracker - Novel task-specific reputation system
 * 
 * Key Innovation: Different task categories have different decay half-lives.
 * This preserves expertise signals for slow-changing domains (e.g., governance)
 * while clearing stale data for fast-moving domains (e.g., threat detection).
 */
export class ReputationTracker {
    private reputations: Map<string, ReputationEntry> = new Map();
    private updates: ReputationUpdate[] = [];
    private decayConfigs: Map<TaskCategory, DecayConfig> = new Map();

    /** Base reputation score for new agents */
    private readonly BASE_SCORE = 1000;

    constructor(customDecayConfigs?: DecayConfig[]) {
        // Initialize decay configs
        const configs = customDecayConfigs || DEFAULT_DECAY_CONFIG;
        for (const config of configs) {
            this.decayConfigs.set(config.category, config);
        }
    }

    /**
     * Initialize reputation for a new agent
     */
    initializeAgent(agentId: string): ReputationEntry {
        const now = Date.now();
        const categoryScores = new Map<TaskCategory, number>();
        const categoryLastUpdated = new Map<TaskCategory, number>();

        // Initialize all categories with base score
        for (const category of Object.values(TaskCategory)) {
            categoryScores.set(category as TaskCategory, this.BASE_SCORE);
            categoryLastUpdated.set(category as TaskCategory, now);
        }

        const entry: ReputationEntry = {
            agentId,
            overallScore: this.BASE_SCORE,
            categoryScores,
            categoryLastUpdated,
            totalProofsSubmitted: 0,
            accurateProofs: 0,
            falsePositives: 0,
            falseNegatives: 0,
            slashCount: 0,
            createdAt: now,
            lastActiveAt: now
        };

        this.reputations.set(agentId, entry);
        return entry;
    }

    /**
     * Update reputation for a specific task category
     */
    updateReputation(
        agentId: string,
        category: TaskCategory,
        delta: number,
        reason: string
    ): ReputationEntry {
        let entry = this.reputations.get(agentId);
        if (!entry) {
            entry = this.initializeAgent(agentId);
        }

        const now = Date.now();

        // Apply decay before update
        this.applyDecay(entry, category, now);

        // Update category score
        const currentScore = entry.categoryScores.get(category) || this.BASE_SCORE;
        const newScore = Math.max(0, currentScore + delta);
        entry.categoryScores.set(category, newScore);
        entry.categoryLastUpdated.set(category, now);

        // Recalculate overall score
        entry.overallScore = this.calculateOverallScore(entry);
        entry.lastActiveAt = now;

        this.reputations.set(agentId, entry);

        // Record update
        this.updates.push({
            agentId,
            category,
            delta,
            reason,
            timestamp: now
        });

        return entry;
    }

    /**
     * Record a successful proof submission
     */
    recordProofSuccess(agentId: string, isAccurate: boolean): void {
        let entry = this.reputations.get(agentId);
        if (!entry) {
            entry = this.initializeAgent(agentId);
        }

        entry.totalProofsSubmitted++;
        if (isAccurate) {
            entry.accurateProofs++;
            this.updateReputation(agentId, TaskCategory.THREAT_DETECTION, 10, 'Accurate proof');
        }
        entry.lastActiveAt = Date.now();
        this.reputations.set(agentId, entry);
    }

    /**
     * Record a false positive
     */
    recordFalsePositive(agentId: string): void {
        let entry = this.reputations.get(agentId);
        if (!entry) {
            entry = this.initializeAgent(agentId);
        }

        entry.falsePositives++;
        this.updateReputation(agentId, TaskCategory.THREAT_DETECTION, -50, 'False positive');
        this.reputations.set(agentId, entry);
    }

    /**
     * Record a false negative
     */
    recordFalseNegative(agentId: string): void {
        let entry = this.reputations.get(agentId);
        if (!entry) {
            entry = this.initializeAgent(agentId);
        }

        entry.falseNegatives++;
        this.updateReputation(agentId, TaskCategory.THREAT_DETECTION, -30, 'False negative');
        this.reputations.set(agentId, entry);
    }

    /**
     * Record a slash event
     */
    recordSlash(agentId: string, severity: number): void {
        let entry = this.reputations.get(agentId);
        if (!entry) {
            entry = this.initializeAgent(agentId);
        }

        entry.slashCount++;
        // Slash affects all categories proportionally
        for (const category of Object.values(TaskCategory)) {
            this.updateReputation(
                agentId,
                category as TaskCategory,
                -severity * 10,
                'Slashing penalty'
            );
        }
        this.reputations.set(agentId, entry);
    }

    /**
     * Get reputation with decay applied
     */
    getReputation(agentId: string): ReputationEntry | undefined {
        const entry = this.reputations.get(agentId);
        if (!entry) return undefined;

        // Apply decay to all categories
        const now = Date.now();
        for (const category of Object.values(TaskCategory)) {
            this.applyDecay(entry, category as TaskCategory, now);
        }

        // Recalculate overall
        entry.overallScore = this.calculateOverallScore(entry);
        this.reputations.set(agentId, entry);

        return entry;
    }

    /**
     * Get category-specific reputation
     */
    getCategoryReputation(agentId: string, category: TaskCategory): number {
        const entry = this.getReputation(agentId);
        if (!entry) return 0;
        return entry.categoryScores.get(category) || 0;
    }

    /**
     * Get accuracy rate for an agent
     */
    getAccuracyRate(agentId: string): number {
        const entry = this.reputations.get(agentId);
        if (!entry || entry.totalProofsSubmitted === 0) return 0;
        return entry.accurateProofs / entry.totalProofsSubmitted;
    }

    /**
     * Fork reputation inheritance (Novel Patent Claim)
     * When an agent forks, child inherits weighted reputation from parent
     */
    inheritReputation(
        parentAgentId: string,
        childAgentId: string,
        inheritanceFactor: number // 0-1, based on model similarity
    ): ReputationEntry {
        const parent = this.getReputation(parentAgentId);
        if (!parent) {
            return this.initializeAgent(childAgentId);
        }

        const now = Date.now();
        const categoryScores = new Map<TaskCategory, number>();
        const categoryLastUpdated = new Map<TaskCategory, number>();

        // Inherit scores with factor
        for (const [category, score] of parent.categoryScores.entries()) {
            const inheritedScore = Math.floor(score * inheritanceFactor);
            categoryScores.set(category, Math.max(100, inheritedScore));
            categoryLastUpdated.set(category, now);
        }

        const child: ReputationEntry = {
            agentId: childAgentId,
            overallScore: Math.floor(parent.overallScore * inheritanceFactor),
            categoryScores,
            categoryLastUpdated,
            totalProofsSubmitted: 0, // Fresh start for proofs
            accurateProofs: 0,
            falsePositives: 0,
            falseNegatives: 0,
            slashCount: 0,
            createdAt: now,
            lastActiveAt: now
        };

        this.reputations.set(childAgentId, child);

        console.log(
            `[ReputationTracker] ${childAgentId} inherited ${(inheritanceFactor * 100).toFixed(0)}% ` +
            `reputation from ${parentAgentId} (${child.overallScore} points)`
        );

        return child;
    }

    /**
     * Get reputation leaderboard
     */
    getLeaderboard(limit: number = 10): ReputationEntry[] {
        const entries = Array.from(this.reputations.values());

        // Apply decay to all
        const now = Date.now();
        for (const entry of entries) {
            for (const category of Object.values(TaskCategory)) {
                this.applyDecay(entry, category as TaskCategory, now);
            }
            entry.overallScore = this.calculateOverallScore(entry);
        }

        return entries
            .sort((a, b) => b.overallScore - a.overallScore)
            .slice(0, limit);
    }

    // --- Private Methods ---

    /**
     * Apply time-based decay to a category score
     * Novel: Each category has its own half-life
     */
    private applyDecay(entry: ReputationEntry, category: TaskCategory, now: number): void {
        const config = this.decayConfigs.get(category);
        if (!config) return;

        const lastUpdated = entry.categoryLastUpdated.get(category) || entry.createdAt;
        const elapsed = now - lastUpdated;

        if (elapsed <= 0) return;

        const currentScore = entry.categoryScores.get(category) || this.BASE_SCORE;

        // Exponential decay: score * e^(-λt) where λ = ln(2) / half-life
        const lambda = Math.LN2 / config.halfLifeMs;
        const decayFactor = Math.exp(-lambda * elapsed);
        const decayedScore = Math.max(config.minScore, currentScore * decayFactor);

        entry.categoryScores.set(category, decayedScore);
        entry.categoryLastUpdated.set(category, now);
    }

    /**
     * Calculate overall score from category scores
     */
    private calculateOverallScore(entry: ReputationEntry): number {
        let total = 0;
        let count = 0;

        for (const score of entry.categoryScores.values()) {
            total += score;
            count++;
        }

        return count > 0 ? Math.floor(total / count) : this.BASE_SCORE;
    }
}
