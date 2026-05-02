/**
 * KAIRON - Multi-Dimensional Conflict Resolution (MDCR)
 * Provides semantic conflict analysis and resolution
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value, HLC } from '../types';
import { MLEngine } from '../ai/MLEngine';

export interface MDCRConfig {
    enableMLResolution: boolean;
    enableSemanticAnalysis: boolean;
    enableUserContext: boolean;
    learningRate: number;
    minConfidence: number;
}

export interface ConflictOperation {
    id: string;
    type: 'set' | 'delete' | 'merge' | 'compute';
    key: string;
    payload: Value;
    clock: HLC;
    identity: string;
    deps: string[];
    hash: string;
}

export interface ConflictAnalysis {
    key: string;
    operations: ConflictOperation[];
    conflictType: 'concurrent' | 'causally_related' | 'semantic';
    confidence: number;
    recommendedStrategy: string;
    semanticContext?: Record<string, any>;
}

export interface ResolutionResult {
    key: string;
    resolvedValue: Value;
    strategy: string;
    confidence: number;
    explanation: string;
}

export interface ConflictContext {
    key: string;
    operations: ConflictOperation[];
    currentState: Map<string, Value>;
    timestamp: number;
}

export interface DimensionScores {
    causal: number;      // Based on causal ordering
    semantic: number;    // Based on content analysis
    temporal: number;    // Based on time gaps
    identity: number;    // Based on user priority
}

export class MultiDimensionalConflictResolution {
    private config: MDCRConfig;
    private mlEngine?: MLEngine;
    private resolutionHistory: Map<string, ResolutionResult[]> = new Map();

    constructor(config: Partial<MDCRConfig>, mlEngine?: MLEngine) {
        this.config = {
            enableMLResolution: config.enableMLResolution ?? true,
            enableSemanticAnalysis: config.enableSemanticAnalysis ?? true,
            enableUserContext: config.enableUserContext ?? true,
            learningRate: config.learningRate ?? 0.1,
            minConfidence: config.minConfidence ?? 0.6
        };
        this.mlEngine = mlEngine;
    }

    /**
     * Analyze conflict between operations
     */
    async analyzeConflict(
        key: string,
        operations: ConflictOperation[],
        currentState: Map<string, Value>
    ): Promise<ConflictAnalysis> {
        // Determine conflict type
        const conflictType = this.determineConflictType(operations);

        // Calculate confidence based on operation similarity
        const confidence = this.calculateConfidence(operations);

        // Determine recommended strategy
        const recommendedStrategy = this.recommendStrategy(operations, conflictType);

        return {
            key,
            operations,
            conflictType,
            confidence,
            recommendedStrategy,
            semanticContext: this.config.enableSemanticAnalysis
                ? this.extractSemanticContext(key, operations, currentState)
                : undefined
        };
    }

    /**
     * Resolve conflict based on analysis
     */
    async resolveConflict(analysis: ConflictAnalysis): Promise<ResolutionResult> {
        const { key, operations, recommendedStrategy } = analysis;

        // Get the resolved value based on strategy
        let resolvedValue: Value;

        switch (recommendedStrategy) {
            case 'last_write_wins':
                resolvedValue = this.lastWriteWins(operations);
                break;
            case 'first_write_wins':
                resolvedValue = this.firstWriteWins(operations);
                break;
            case 'merge':
                resolvedValue = this.mergeValues(operations);
                break;
            default:
                resolvedValue = this.lastWriteWins(operations);
        }

        const result: ResolutionResult = {
            key,
            resolvedValue,
            strategy: recommendedStrategy,
            confidence: analysis.confidence,
            explanation: `Resolved using ${recommendedStrategy} strategy`
        };

        // Record for learning
        const history = this.resolutionHistory.get(key) || [];
        history.push(result);
        this.resolutionHistory.set(key, history.slice(-100));

        return result;
    }

    private determineConflictType(operations: ConflictOperation[]): 'concurrent' | 'causally_related' | 'semantic' {
        if (operations.length < 2) return 'concurrent';

        // Check if any operation depends on another
        for (const op of operations) {
            for (const other of operations) {
                if (op.deps.includes(other.id)) {
                    return 'causally_related';
                }
            }
        }

        return 'concurrent';
    }

    private calculateConfidence(operations: ConflictOperation[]): number {
        if (operations.length === 0) return 0;
        if (operations.length === 1) return 1;

        // Higher confidence when operations are similar
        let similarity = 0;
        for (let i = 0; i < operations.length - 1; i++) {
            if (operations[i].type === operations[i + 1].type) {
                similarity += 0.3;
            }
        }

        return Math.min(0.5 + similarity, 1);
    }

    private recommendStrategy(operations: ConflictOperation[], conflictType: string): string {
        if (conflictType === 'causally_related') {
            return 'last_write_wins';
        }

        // Check if all operations are merges
        if (operations.every(op => op.type === 'merge')) {
            return 'merge';
        }

        return 'last_write_wins';
    }

    private extractSemanticContext(
        key: string,
        operations: ConflictOperation[],
        currentState: Map<string, Value>
    ): Record<string, any> {
        return {
            keyPattern: key.includes('/') ? 'path' : 'simple',
            operationTypes: [...new Set(operations.map(op => op.type))],
            identities: [...new Set(operations.map(op => op.identity))],
            hasCurrentValue: currentState.has(key)
        };
    }

    private lastWriteWins(operations: ConflictOperation[]): Value {
        if (operations.length === 0) return { type: 'null' };

        return operations.reduce((latest, op) => {
            if (!latest) return op;
            if (op.clock.wallTime > latest.clock.wallTime) return op;
            if (op.clock.wallTime === latest.clock.wallTime &&
                op.clock.logical > latest.clock.logical) return op;
            return latest;
        }).payload;
    }

    private firstWriteWins(operations: ConflictOperation[]): Value {
        if (operations.length === 0) return { type: 'null' };

        return operations.reduce((earliest, op) => {
            if (!earliest) return op;
            if (op.clock.wallTime < earliest.clock.wallTime) return op;
            if (op.clock.wallTime === earliest.clock.wallTime &&
                op.clock.logical < earliest.clock.logical) return op;
            return earliest;
        }).payload;
    }

    private mergeValues(operations: ConflictOperation[]): Value {
        if (operations.length === 0) return { type: 'null' };
        if (operations.length === 1) return operations[0].payload;

        // Simple merge: return last write for now
        // Could be extended to merge lists, maps, etc.
        return this.lastWriteWins(operations);
    }

    /**
     * Get stats
     */
    getStats(): Record<string, any> {
        return {
            resolutionHistorySize: this.resolutionHistory.size,
            config: this.config
        };
    }
}
