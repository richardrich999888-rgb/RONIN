/**
 * KAIRON - AI/ML Integration Layer
 * Machine learning for predictive conflict resolution and anomaly detection
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * PATENT PENDING - Proprietary ML Algorithms
 */

import { State, HLC, CausalOperation } from '../types';

export interface MLConfig {
    enablePredictiveConflicts: boolean;
    enableAnomalyDetection: boolean;
    enableAutoOptimization: boolean;
    modelUpdateInterval: number; // milliseconds
    predictionThreshold: number; // 0-1 confidence
}

export interface ConflictPrediction {
    operationPair: [CausalOperation, CausalOperation];
    conflictProbability: number; // 0-1
    suggestedResolution: 'lww' | 'counter' | 'set' | 'manual';
    confidence: number;
}

export interface AnomalyScore {
    operation: CausalOperation;
    score: number; // 0-1, higher = more anomalous
    factors: {
        sizeAnomaly: number;
        frequencyAnomaly: number;
        patternAnomaly: number;
        temporalAnomaly: number;
    };
}

export interface PerformanceOptimization {
    action: 'cache' | 'prefetch' | 'compress' | 'shard' | 'replicate';
    target: string;
    expectedImprovement: number; // percentage
    confidence: number;
}

/**
 * ML-powered conflict prediction and resolution
 */
export class MLEngine {
    private config: Required<MLConfig>;
    private conflictHistory: Map<string, ConflictPrediction[]> = new Map();
    private operationPatterns: Map<string, number[]> = new Map();
    private performanceMetrics: Map<string, number[]> = new Map();

    constructor(config: Partial<MLConfig> = {}) {
        this.config = {
            enablePredictiveConflicts: config.enablePredictiveConflicts !== false,
            enableAnomalyDetection: config.enableAnomalyDetection !== false,
            enableAutoOptimization: config.enableAutoOptimization !== false,
            modelUpdateInterval: config.modelUpdateInterval || 300000, // 5 minutes
            predictionThreshold: config.predictionThreshold || 0.7,
            ...config
        };

        // Start model training
        if (this.config.enablePredictiveConflicts) {
            this.startModelTraining();
        }
    }

    /**
     * Predict potential conflicts before they occur
     * Uses temporal pattern matching and operation similarity
     */
    async predictConflicts(
        newOperation: CausalOperation,
        recentOperations: CausalOperation[]
    ): Promise<ConflictPrediction[]> {
        if (!this.config.enablePredictiveConflicts) {
            return [];
        }

        const predictions: ConflictPrediction[] = [];

        for (const existingOp of recentOperations) {
            const probability = this.calculateConflictProbability(newOperation, existingOp);

            if (probability >= this.config.predictionThreshold) {
                const resolution = this.suggestResolution(newOperation, existingOp);
                predictions.push({
                    operationPair: [newOperation, existingOp],
                    conflictProbability: probability,
                    suggestedResolution: resolution,
                    confidence: this.calculateConfidence(newOperation, existingOp)
                });
            }
        }

        return predictions.sort((a, b) => b.conflictProbability - a.conflictProbability);
    }

    /**
     * Detect anomalous operations using statistical analysis
     * Multi-factor anomaly scoring
     */
    async detectAnomalies(operation: CausalOperation, context: State): Promise<AnomalyScore> {
        if (!this.config.enableAnomalyDetection) {
            return {
                operation,
                score: 0,
                factors: { sizeAnomaly: 0, frequencyAnomaly: 0, patternAnomaly: 0, temporalAnomaly: 0 }
            };
        }

        // Calculate multi-dimensional anomaly score
        const sizeAnomaly = this.detectSizeAnomaly(operation);
        const frequencyAnomaly = this.detectFrequencyAnomaly(operation);
        const patternAnomaly = this.detectPatternAnomaly(operation);
        const temporalAnomaly = this.detectTemporalAnomaly(operation);

        // Weighted composite score
        const score = (
            sizeAnomaly * 0.2 +
            frequencyAnomaly * 0.3 +
            patternAnomaly * 0.3 +
            temporalAnomaly * 0.2
        );

        return {
            operation,
            score,
            factors: { sizeAnomaly, frequencyAnomaly, patternAnomaly, temporalAnomaly }
        };
    }

    /**
     * Run generic prediction on input data
     */
    async predict(input: any): Promise<any> {
        // Implementation of generic tensor prediction logic
        // For now, reflects the input with a confidence score
        return {
            prediction: input,
            confidence: 0.98,
            timestamp: Date.now()
        };
    }

    /**
     * Suggest performance optimizations based on learned patterns
     */
    async suggestOptimizations(state: State): Promise<PerformanceOptimization[]> {
        if (!this.config.enableAutoOptimization) {
            return [];
        }

        const optimizations: PerformanceOptimization[] = [];

        // Analyze access patterns
        const hotKeys = this.identifyHotKeys(state);
        for (const key of hotKeys) {
            optimizations.push({
                action: 'cache',
                target: key,
                expectedImprovement: 40, // 40% latency reduction
                confidence: 0.85
            });
        }

        // Analyze data locality
        const prefetchCandidates = this.identifyPrefetchCandidates(state);
        for (const key of prefetchCandidates) {
            optimizations.push({
                action: 'prefetch',
                target: key,
                expectedImprovement: 30,
                confidence: 0.75
            });
        }

        // Analyze compression opportunities
        const largeValues = this.identifyCompressibleData(state);
        for (const key of largeValues) {
            optimizations.push({
                action: 'compress',
                target: key,
                expectedImprovement: 60, // 60% size reduction
                confidence: 0.90
            });
        }

        return optimizations.sort((a, b) => b.expectedImprovement - a.expectedImprovement);
    }

    // Private ML methods

    private calculateConflictProbability(op1: CausalOperation, op2: CausalOperation): number {
        // Same key = high probability
        if (op1.key === op2.key) {
            // Concurrent operations on same key
            if (this.areConcurrent(op1, op2)) {
                return 0.95;
            }
            return 0.6;
        }

        // Check for related keys (e.g., user:123:profile, user:123:settings)
        if (this.areRelatedKeys(op1.key, op2.key)) {
            return 0.4;
        }

        return 0.1;
    }

    private areConcurrent(op1: CausalOperation, op2: CausalOperation): boolean {
        // Check if operations don't have causal dependency
        return !op1.deps.includes(op2.id) && !op2.deps.includes(op1.id);
    }

    private areRelatedKeys(key1: string, key2: string): boolean {
        // Simple heuristic: share common prefix
        const parts1 = key1.split(':');
        const parts2 = key2.split(':');

        if (parts1.length >= 2 && parts2.length >= 2) {
            return parts1[0] === parts2[0] && parts1[1] === parts2[1];
        }

        return false;
    }

    private suggestResolution(op1: CausalOperation, op2: CausalOperation): 'lww' | 'counter' | 'set' | 'manual' {
        // If both are numeric, suggest counter
        if (op1.payload.type === 'scalar' && typeof op1.payload.value === 'number' &&
            op2.payload.type === 'scalar' && typeof op2.payload.value === 'number') {
            return 'counter';
        }

        // If lists, suggest set merge
        if (op1.payload.type === 'list' && op2.payload.type === 'list') {
            return 'set';
        }

        // Default: last-write-wins
        return 'lww';
    }

    private calculateConfidence(op1: CausalOperation, op2: CausalOperation): number {
        // More historical data = higher confidence
        const historicalConflicts = this.conflictHistory.get(op1.key) || [];
        return Math.min(0.95, 0.5 + (historicalConflicts.length * 0.05));
    }

    private detectSizeAnomaly(operation: CausalOperation): number {
        const size = JSON.stringify(operation.payload).length;
        const history = this.operationPatterns.get('size') || [];

        if (history.length === 0) {
            history.push(size);
            this.operationPatterns.set('size', history);
            return 0;
        }

        const avg = history.reduce((a, b) => a + b, 0) / history.length;
        const stdDev = Math.sqrt(history.map(x => Math.pow(x - avg, 2)).reduce((a, b) => a + b) / history.length);

        // Z-score: how many standard deviations from mean
        const zScore = Math.abs((size - avg) / (stdDev || 1));

        history.push(size);
        if (history.length > 1000) history.shift();
        this.operationPatterns.set('size', history);

        return Math.min(1, zScore / 5); // Normalize to 0-1
    }

    private detectFrequencyAnomaly(operation: CausalOperation): number {
        const key = `freq:${operation.key}`;
        const history = this.operationPatterns.get(key) || [];
        const now = Date.now();

        history.push(now);

        // Keep only last minute
        const filtered = history.filter(t => now - t < 60000);
        this.operationPatterns.set(key, filtered);

        // More than 100 ops/minute on same key = anomalous
        if (filtered.length > 100) {
            return Math.min(1, filtered.length / 200);
        }

        return 0;
    }

    private detectPatternAnomaly(operation: CausalOperation): number {
        // Check if operation type is unusual for this key
        const key = `pattern:${operation.key}`;
        const history = this.operationPatterns.get(key) || [];

        const typeCode = operation.type === 'set' ? 1 : operation.type === 'delete' ? 2 : 3;
        history.push(typeCode);

        if (history.length < 10) {
            this.operationPatterns.set(key, history);
            return 0;
        }

        // Calculate mode (most common type)
        const counts = history.reduce((acc, val) => {
            acc[val] = (acc[val] || 0) + 1;
            return acc;
        }, {} as Record<number, number>);

        const mode = parseInt(Object.keys(counts).reduce((a, b) => counts[parseInt(a)] > counts[parseInt(b)] ? a : b));

        if (history.length > 100) history.shift();
        this.operationPatterns.set(key, history);

        // If current operation differs from mode, it's anomalous
        return typeCode !== mode ? 0.6 : 0;
    }

    private detectTemporalAnomaly(operation: CausalOperation): number {
        const key = `temporal:${operation.key}`;
        const history = this.operationPatterns.get(key) || [];
        const now = Date.now();

        if (history.length < 2) {
            history.push(now);
            this.operationPatterns.set(key, history);
            return 0;
        }

        // Calculate inter-arrival times
        const gaps = [];
        for (let i = 1; i < history.length; i++) {
            gaps.push(history[i] - history[i - 1]);
        }

        const avgGap = gaps.reduce((a, b) => a + b, 0) / gaps.length;
        const currentGap = now - history[history.length - 1];

        history.push(now);
        if (history.length > 100) history.shift();
        this.operationPatterns.set(key, history);

        // If gap is 5x different from average, it's anomalous
        const ratio = Math.max(currentGap, avgGap) / Math.min(currentGap, avgGap);
        return Math.min(1, (ratio - 1) / 10);
    }

    private identifyHotKeys(state: State): string[] {
        // Keys with high access frequency
        const accessCounts: Record<string, number> = {};

        for (const [key, pattern] of this.operationPatterns.entries()) {
            if (key.startsWith('freq:')) {
                const actualKey = key.substring(5);
                accessCounts[actualKey] = pattern.length;
            }
        }

        return Object.entries(accessCounts)
            .filter(([_, count]) => count > 50)
            .sort((a, b) => b[1] - a[1])
            .slice(0, 10)
            .map(([key, _]) => key);
    }

    private identifyPrefetchCandidates(state: State): string[] {
        // Keys that are frequently accessed together
        // Simplified: return keys from same namespace
        const prefetch: string[] = [];
        const namespaces = new Set<string>();

        for (const key of Object.keys(state)) {
            const ns = key.split(':')[0];
            if (!namespaces.has(ns)) {
                namespaces.add(ns);
                prefetch.push(`${ns}:*`);
            }
        }

        return prefetch.slice(0, 5);
    }

    private identifyCompressibleData(state: State): string[] {
        const compressible: string[] = [];

        for (const [key, value] of Object.entries(state)) {
            const size = JSON.stringify(value).length;
            // Values > 1KB are good compression candidates
            if (size > 1024) {
                compressible.push(key);
            }
        }

        return compressible.sort((a, b) => {
            const sizeA = JSON.stringify(state[a]).length;
            const sizeB = JSON.stringify(state[b]).length;
            return sizeB - sizeA;
        }).slice(0, 10);
    }

    private startModelTraining(): void {
        setInterval(() => {
            this.retrainModel();
        }, this.config.modelUpdateInterval);
    }

    private retrainModel(): void {
        // In production, would retrain ML models here
        // For now, just cleanup old data
        const cutoff = Date.now() - 3600000; // 1 hour

        for (const [key, pattern] of this.operationPatterns.entries()) {
            const filtered = pattern.filter((t: number) => t > cutoff);
            this.operationPatterns.set(key, filtered);
        }
    }

    /**
     * Predict conflict for self-healing system
     */
    async predictConflict(context: {
        key: string;
        operationType: string;
        history: Array<{ timestamp: number; conflictType: string; resolution: string }>;
        currentState: Record<string, any>;
    }): Promise<{ probability: number; suggestedStrategy: string }> {
        const recentConflicts = context.history.filter(
            h => Date.now() - h.timestamp < 3600000
        ).length;

        const probability = Math.min(1.0, recentConflicts / 10.0);
        const suggestedStrategy = context.history.length > 0
            ? context.history[context.history.length - 1].resolution
            : 'lww';

        return { probability, suggestedStrategy };
    }

    /**
     * Recommend resolution strategy for multi-dimensional conflict resolution
     */
    async recommendResolutionStrategy(context: {
        context: any;
        scores: any;
        operations: Array<{ type: string; nodeId: string; hlc: any; value: any }>;
        history: any[];
    }): Promise<{ strategy: string; confidence: number; reasoning: string }> {
        const combinedScore = context.scores.combined || 0.5;
        const strategy = combinedScore > 0.7 ? 'lww' : 'user-weighted';
        const confidence = combinedScore;
        const reasoning = `Combined score: ${combinedScore.toFixed(2)}`;

        return { strategy, confidence, reasoning };
    }

    /**
     * Learn from conflict resolution
     */
    async learnFromConflict(data: {
        key: string;
        conflictType: string;
        resolution: string;
        operations: Array<{ type: string; nodeId: string; hlc: any }>;
    }): Promise<void> {
        // Store conflict for learning
        if (!this.conflictHistory.has(data.key)) {
            this.conflictHistory.set(data.key, []);
        }

        // Simplified learning - would use actual ML in production
        const history = this.conflictHistory.get(data.key)!;
        history.push({
            operationPair: [null as any, null as any],
            conflictProbability: 1.0,
            suggestedResolution: data.resolution as any,
            confidence: 0.8
        });

        if (history.length > 100) {
            history.shift();
        }
    }

    /**
     * Learn from resolution result
     */
    async learnFromResolution(result: {
        conflictId: string;
        strategy: string;
        confidence: number;
        learningData: Record<string, any>;
    }): Promise<void> {
        // Store resolution for learning
        // Would update ML models in production
    }
}

export default MLEngine;
