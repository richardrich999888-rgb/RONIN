/**
 * KAIRON - Determinism Checker
 * Verify operations execute deterministically
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { Value } from '../types';
import { StateStore } from '../runtime';
import { StateHasher } from './state_hash';
import { TimeProvider, SystemTimeProvider } from '../types';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface DeterminismResult {
    deterministic: boolean;
    iterations: number;
    hashes: string[];
    divergencePoint?: number;
}

// ═══════════════════════════════════════════════════════════════════════════════
// DETERMINISM CHECKER
// ═══════════════════════════════════════════════════════════════════════════════

export class DeterminismChecker {
    private hasher: StateHasher;
    private timeProvider: TimeProvider;

    constructor(timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.hasher = new StateHasher();
        this.timeProvider = timeProvider;
    }

    /**
     * Verify operations are deterministic by replaying multiple times
     */
    async verifyDeterminism(ops: CausalOperation[], iterations: number = 10): Promise<DeterminismResult> {
        if (ops.length === 0) {
            return {
                deterministic: true,
                iterations: 0,
                hashes: []
            };
        }

        return await this.replayMultipleTimes(ops, iterations);
    }

    /**
     * Replay operations multiple times and compare state hashes
     */
    async replayMultipleTimes(ops: CausalOperation[], iterations: number): Promise<DeterminismResult> {
        const hashes: string[] = [];
        const nodeId = ops[0]?.clock.nodeId || 'determinism-check';

        for (let i = 0; i < iterations; i++) {
            const store = new StateStore(nodeId, undefined, undefined, this.timeProvider);

            // Replay all operations
            for (const op of ops) {
                await store.sync([op]);
            }

            // Get final state
            const state = this.extractState(store);
            const hash = await this.hasher.hashState(state);
            hashes.push(hash);

            // Check if this hash matches the first one
            if (i > 0 && hash !== hashes[0]) {
                return {
                    deterministic: false,
                    iterations: i + 1,
                    hashes,
                    divergencePoint: i
                };
            }
        }

        return {
            deterministic: true,
            iterations,
            hashes
        };
    }

    /**
     * Extract state from StateStore as Map
     */
    private extractState(store: StateStore): Map<string, Value> {
        const state = new Map<string, Value>();

        // Query all keys with empty prefix
        const allData = store.query('');

        for (const [key, value] of allData.entries()) {
            state.set(key, value);
        }

        return state;
    }

    /**
     * Compare two states
     */
    private async compareStates(state1: Map<string, Value>, state2: Map<string, Value>): Promise<boolean> {
        return await this.hasher.compareStates(state1, state2);
    }

    /**
     * Detect non-deterministic operations
     */
    async detectNonDeterministicOps(ops: CausalOperation[]): Promise<string[]> {
        const suspiciousOps: string[] = [];

        for (const op of ops) {
            if (this.isLikelyNonDeterministic(op)) {
                suspiciousOps.push(op.id);
            }
        }

        return suspiciousOps;
    }

    /**
     * Check if operation is likely non-deterministic
     */
    private isLikelyNonDeterministic(op: CausalOperation): boolean {
        // Check for common non-deterministic patterns
        const payload = JSON.stringify(op.payload);

        // Date.now(), Math.random(), etc.
        const nonDeterministicPatterns = [
            /Date\.now\(\)/,
            /new Date\(\)/,
            /Math\.random\(\)/,
            /crypto\.getRandomValues/,
            /performance\.now\(\)/
        ];

        return nonDeterministicPatterns.some(pattern => pattern.test(payload));
    }

    /**
     * Get determinism report
     */
    async getDeterminismReport(ops: CausalOperation[], iterations: number = 10): Promise<{
        result: DeterminismResult;
        suspiciousOps: string[];
        recommendation: string;
    }> {
        const result = await this.verifyDeterminism(ops, iterations);
        const suspiciousOps = await this.detectNonDeterministicOps(ops);

        let recommendation = '';
        if (!result.deterministic) {
            recommendation = 'Non-deterministic behavior detected. Check operations at divergence point.';
        } else if (suspiciousOps.length > 0) {
            recommendation = 'Suspicious operations detected that may be non-deterministic.';
        } else {
            recommendation = 'All operations appear deterministic.';
        }

        return {
            result,
            suspiciousOps,
            recommendation
        };
    }
}
