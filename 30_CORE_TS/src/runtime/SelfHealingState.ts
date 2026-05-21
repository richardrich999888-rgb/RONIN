/**
 * KAIRON - Self-Healing Distributed State (SHDS)
 * Automatic conflict detection and resolution using ML
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HLC, Value, CausalOperation } from '../types';
import { MLEngine } from '../ai/MLEngine';

export interface ConflictPrediction {
    key: string;
    probability: number; // 0-1
    predictedTime: number; // milliseconds until conflict
    suggestedStrategy: string;
    confidence: number; // 0-1
}

export interface HealingAction {
    type: 'prevent' | 'resolve' | 'optimize';
    key: string;
    action: string;
    priority: number;
    estimatedImpact: number;
}

export interface StateHealth {
    key: string;
    healthScore: number; // 0-100
    issues: string[];
    lastConflict: number | null;
    conflictCount: number;
    healingActions: HealingAction[];
}

export interface SelfHealingConfig {
    enablePredictiveHealing: boolean;
    enableMLPredictions: boolean;
    conflictThreshold: number; // probability threshold
    healingInterval: number; // milliseconds
    learningRate: number; // 0-1
    enableAutoOptimization: boolean;
}

export class SelfHealingState {
    private config: Required<SelfHealingConfig>;
    private mlEngine: MLEngine;
    private conflictHistory: Map<string, ConflictRecord[]> = new Map();
    private stateHealth: Map<string, StateHealth> = new Map();
    private healingActions: Map<string, HealingAction[]> = new Map();
    private healingInterval: NodeJS.Timeout | null = null;

    constructor(config: Partial<SelfHealingConfig>, mlEngine: MLEngine) {
        this.config = {
            enablePredictiveHealing: config.enablePredictiveHealing !== false,
            enableMLPredictions: config.enableMLPredictions !== false,
            conflictThreshold: config.conflictThreshold || 0.7,
            healingInterval: config.healingInterval || 60000, // 1 minute
            learningRate: config.learningRate || 0.1,
            enableAutoOptimization: config.enableAutoOptimization !== false,
            ...config
        };
        this.mlEngine = mlEngine;

        if (this.config.enablePredictiveHealing) {
            this.startHealingLoop();
        }
    }

    /**
     * Predict conflicts before they occur
     */
    async predictConflicts(
        operations: CausalOperation[],
        currentState: Map<string, Value>
    ): Promise<ConflictPrediction[]> {
        const predictions: ConflictPrediction[] = [];

        for (const op of operations) {
            const key = op.key;

            // Get conflict history for this key
            const history = this.conflictHistory.get(key) || [];

            // Use ML to predict conflict probability
            let probability = 0;
            let suggestedStrategy = 'lww';

            if (this.config.enableMLPredictions) {
                const mlPrediction = await this.mlEngine.predictConflict({
                    key,
                    operationType: op.type,
                    history: history.map(h => ({
                        timestamp: h.timestamp,
                        conflictType: h.conflictType,
                        resolution: h.resolution
                    })),
                    currentState: this.extractStateFeatures(currentState, key)
                });

                probability = mlPrediction.probability;
                suggestedStrategy = mlPrediction.suggestedStrategy;
            } else {
                // Simple heuristic-based prediction
                probability = this.heuristicConflictProbability(key, op, history);
                suggestedStrategy = this.suggestStrategy(key, history);
            }

            if (probability > this.config.conflictThreshold) {
                predictions.push({
                    key,
                    probability,
                    predictedTime: this.estimateConflictTime(key, history),
                    suggestedStrategy,
                    confidence: this.calculateConfidence(history)
                });
            }
        }

        return predictions;
    }

    /**
     * Heal state proactively
     */
    async healState(
        predictions: ConflictPrediction[],
        currentState: Map<string, Value>
    ): Promise<HealingAction[]> {
        const actions: HealingAction[] = [];

        for (const prediction of predictions) {
            const health = this.getStateHealth(prediction.key);

            // Generate healing actions
            const healingActions = this.generateHealingActions(prediction, health);
            actions.push(...healingActions);
        }

        // Execute high-priority actions
        const highPriorityActions = actions
            .filter(a => a.priority >= 8)
            .sort((a, b) => b.priority - a.priority);

        for (const action of highPriorityActions) {
            await this.executeHealingAction(action, currentState);
        }

        return actions;
    }

    /**
     * Record conflict for learning
     */
    recordConflict(
        key: string,
        conflictType: string,
        resolution: string,
        operations: CausalOperation[]
    ): void {
        if (!this.conflictHistory.has(key)) {
            this.conflictHistory.set(key, []);
        }

        const record: ConflictRecord = {
            timestamp: Date.now(),
            conflictType,
            resolution,
            operations: operations.map(op => ({
                type: op.type,
                nodeId: op.clock.nodeId,
                hlc: op.clock
            })),
            resolved: true
        };

        this.conflictHistory.get(key)!.push(record);

        // Update state health
        this.updateStateHealth(key, conflictType);

        // Learn from conflict
        if (this.config.enableMLPredictions) {
            this.mlEngine.learnFromConflict({
                key,
                conflictType,
                resolution,
                operations: record.operations
            });
        }
    }

    /**
     * Get health status for a key
     */
    getStateHealth(key: string): StateHealth {
        if (!this.stateHealth.has(key)) {
            this.stateHealth.set(key, {
                key,
                healthScore: 100,
                issues: [],
                lastConflict: null,
                conflictCount: 0,
                healingActions: []
            });
        }
        return this.stateHealth.get(key)!;
    }

    /**
     * Get all state health statuses
     */
    getAllStateHealth(): StateHealth[] {
        return Array.from(this.stateHealth.values());
    }

    // Private methods

    private startHealingLoop(): void {
        this.healingInterval = setInterval(async () => {
            await this.performPeriodicHealing();
        }, this.config.healingInterval);
    }

    private async performPeriodicHealing(): Promise<void> {
        // Get all keys with health issues
        const unhealthyKeys = Array.from(this.stateHealth.values())
            .filter(h => h.healthScore < 70)
            .map(h => h.key);

        if (unhealthyKeys.length === 0) return;

        // Predict conflicts for unhealthy keys
        const predictions: ConflictPrediction[] = [];
        for (const key of unhealthyKeys) {
            const history = this.conflictHistory.get(key) || [];
            const probability = this.calculateConflictProbability(key, history);

            if (probability > this.config.conflictThreshold) {
                predictions.push({
                    key,
                    probability,
                    predictedTime: this.estimateConflictTime(key, history),
                    suggestedStrategy: this.suggestStrategy(key, history),
                    confidence: this.calculateConfidence(history)
                });
            }
        }

        // Heal state
        await this.healState(predictions, new Map());
    }

    private heuristicConflictProbability(
        key: string,
        operation: CausalOperation,
        history: ConflictRecord[]
    ): number {
        if (history.length === 0) return 0.1;

        // Recent conflicts increase probability
        const recentConflicts = history.filter(
            h => Date.now() - h.timestamp < 3600000 // Last hour
        ).length;

        const baseProbability = Math.min(0.9, recentConflicts * 0.2);

        // Concurrent operations increase probability
        const concurrentOps = history.filter(
            h => Math.abs(Date.now() - h.timestamp) < 60000 // Last minute
        ).length;

        return Math.min(1.0, baseProbability + concurrentOps * 0.1);
    }

    private calculateConflictProbability(
        key: string,
        history: ConflictRecord[]
    ): number {
        if (history.length === 0) return 0;

        const recentConflicts = history.filter(
            h => Date.now() - h.timestamp < 3600000
        ).length;

        return Math.min(1.0, recentConflicts / 10);
    }

    private suggestStrategy(key: string, history: ConflictRecord[]): string {
        if (history.length === 0) return 'lww';

        // Analyze which strategies worked best
        const strategySuccess: Map<string, number> = new Map();

        for (const record of history) {
            const success = record.resolved ? 1 : 0;
            const current = strategySuccess.get(record.resolution) || 0;
            strategySuccess.set(record.resolution, current + success);
        }

        // Return most successful strategy
        let bestStrategy = 'lww';
        let bestScore = 0;

        for (const [strategy, score] of strategySuccess.entries()) {
            if (score > bestScore) {
                bestScore = score;
                bestStrategy = strategy;
            }
        }

        return bestStrategy;
    }

    private estimateConflictTime(key: string, history: ConflictRecord[]): number {
        if (history.length < 2) return 3600000; // Default: 1 hour

        // Calculate average time between conflicts
        const intervals: number[] = [];
        for (let i = 1; i < history.length; i++) {
            intervals.push(history[i].timestamp - history[i - 1].timestamp);
        }

        const avgInterval = intervals.reduce((a, b) => a + b, 0) / intervals.length;
        return avgInterval;
    }

    private calculateConfidence(history: ConflictRecord[]): number {
        if (history.length === 0) return 0.5;

        // More history = higher confidence
        const historyFactor = Math.min(1.0, history.length / 10);

        // Recent conflicts = higher confidence
        const recentConflicts = history.filter(
            h => Date.now() - h.timestamp < 3600000
        ).length;
        const recencyFactor = Math.min(1.0, recentConflicts / 5);

        return (historyFactor + recencyFactor) / 2;
    }

    private generateHealingActions(
        prediction: ConflictPrediction,
        health: StateHealth
    ): HealingAction[] {
        const actions: HealingAction[] = [];

        // Prevent conflict
        if (prediction.probability > 0.8) {
            actions.push({
                type: 'prevent',
                key: prediction.key,
                action: `Switch to ${prediction.suggestedStrategy} strategy`,
                priority: 9,
                estimatedImpact: prediction.probability * 100
            });
        }

        // Optimize if health is poor
        if (health.healthScore < 50) {
            actions.push({
                type: 'optimize',
                key: prediction.key,
                action: 'Optimize merge strategy and caching',
                priority: 7,
                estimatedImpact: 20
            });
        }

        return actions;
    }

    private async executeHealingAction(
        action: HealingAction,
        currentState: Map<string, Value>
    ): Promise<void> {
        // Execute healing action (would integrate with runtime in production)
        if (!this.healingActions.has(action.key)) {
            this.healingActions.set(action.key, []);
        }
        this.healingActions.get(action.key)!.push(action);

        // Update health
        const health = this.getStateHealth(action.key);
        health.healingActions.push(action);

        // Simulate improvement
        health.healthScore = Math.min(100, health.healthScore + action.estimatedImpact * 0.1);
    }

    private updateStateHealth(key: string, conflictType: string): void {
        const health = this.getStateHealth(key);
        health.conflictCount++;
        health.lastConflict = Date.now();
        health.issues.push(conflictType);

        // Decrease health score
        health.healthScore = Math.max(0, health.healthScore - 10);

        // Remove old issues
        if (health.issues.length > 10) {
            health.issues.shift();
        }
    }

    private extractStateFeatures(
        state: Map<string, Value>,
        key: string
    ): Record<string, any> {
        const value = state.get(key);
        return {
            hasValue: value !== undefined,
            valueType: value?.type || 'none',
            valueSize: value ? JSON.stringify(value).length : 0,
            totalKeys: state.size
        };
    }

    /**
     * Get healing statistics
     */
    getStats(): {
        totalConflicts: number;
        predictedConflicts: number;
        healedConflicts: number;
        averageHealthScore: number;
        totalHealingActions: number;
    } {
        const allHealth = Array.from(this.stateHealth.values());
        const totalConflicts = allHealth.reduce((sum, h) => sum + h.conflictCount, 0);
        const avgHealthScore = allHealth.length > 0
            ? allHealth.reduce((sum, h) => sum + h.healthScore, 0) / allHealth.length
            : 100;
        const totalActions = Array.from(this.healingActions.values())
            .reduce((sum, actions) => sum + actions.length, 0);

        return {
            totalConflicts,
            predictedConflicts: 0, // Would track in production
            healedConflicts: 0, // Would track in production
            averageHealthScore: avgHealthScore,
            totalHealingActions: totalActions
        };
    }

    /**
     * Destroy healing system
     */
    destroy(): void {
        if (this.healingInterval) {
            clearInterval(this.healingInterval);
            this.healingInterval = null;
        }
    }
}

interface ConflictRecord {
    timestamp: number;
    conflictType: string;
    resolution: string;
    operations: Array<{
        type: string;
        nodeId: string;
        hlc: HLC;
    }>;
    resolved: boolean;
}




















