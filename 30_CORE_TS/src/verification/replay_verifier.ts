/**
 * KAIRON - Replay Verifier
 * Replay operations in different orders and verify convergence
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { Value } from '../types';
import { StateStore } from '../runtime';
import { StateHasher } from './state_hash';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface ReplayResult {
    success: boolean;
    canonicalHash: string;
    randomHash: string;
    matched: boolean;
    operations: number;
    seed: number;
}

// ═══════════════════════════════════════════════════════════════════════════════
// REPLAY VERIFIER
// ═══════════════════════════════════════════════════════════════════════════════

export class ReplayVerifier {
    private hasher: StateHasher;

    constructor() {
        this.hasher = new StateHasher();
    }

    /**
     * Replay operations in random order and compare with canonical order
     */
    async replayInRandomOrder(ops: CausalOperation[], seed?: number): Promise<ReplayResult> {
        if (ops.length === 0) {
            return {
                success: true,
                canonicalHash: '',
                randomHash: '',
                matched: true,
                operations: 0,
                seed: seed || 0
            };
        }

        const actualSeed = seed ?? Date.now();

        // Get canonical order hash
        const canonicalHash = await this.replayAndHash(ops);

        // Shuffle and replay
        const shuffled = this.shuffleOperations(ops, actualSeed);
        const randomHash = await this.replayAndHash(shuffled);

        return {
            success: true,
            canonicalHash,
            randomHash,
            matched: canonicalHash === randomHash,
            operations: ops.length,
            seed: actualSeed
        };
    }

    /**
     * Compare replay with canonical order
     */
    async compareWithCanonicalOrder(ops: CausalOperation[], shuffledOps: CausalOperation[]): Promise<boolean> {
        const canonicalHash = await this.replayAndHash(ops);
        const shuffledHash = await this.replayAndHash(shuffledOps);

        return canonicalHash === shuffledHash;
    }

    /**
     * Replay operations and compute state hash
     */
    private async replayAndHash(ops: CausalOperation[]): Promise<string> {
        const nodeId = ops[0]?.clock.nodeId || 'replay-verify';
        const store = new StateStore(nodeId);

        // Replay all operations
        for (const op of ops) {
            await store.sync([op]);
        }

        // Extract and hash final state
        const state = this.extractState(store);
        return await this.hasher.hashState(state);
    }

    /**
     * Extract state from StateStore
     */
    private extractState(store: StateStore): Map<string, Value> {
        const state = new Map<string, Value>();
        const allData = store.query('');

        for (const [key, value] of allData.entries()) {
            state.set(key, value);
        }

        return state;
    }

    /**
     * Shuffle operations deterministically with seed
     */
    private shuffleOperations(ops: CausalOperation[], seed: number): CausalOperation[] {
        const shuffled = [...ops];
        let random = seed;

        // Fisher-Yates shuffle with seeded random
        for (let i = shuffled.length - 1; i > 0; i--) {
            // Linear congruential generator
            random = (random * 1103515245 + 12345) & 0x7fffffff;
            const j = random % (i + 1);
            [shuffled[i], shuffled[j]] = [shuffled[j], shuffled[i]];
        }

        return shuffled;
    }

    /**
     * Generate multiple replays with different seeds
     */
    async multipleReplays(ops: CausalOperation[], iterations: number): Promise<{
        totalReplays: number;
        successfulReplays: number;
        failedReplays: number;
        seeds: number[];
        results: ReplayResult[];
    }> {
        const results: ReplayResult[] = [];
        const seeds: number[] = [];
        let successfulReplays = 0;
        let failedReplays = 0;

        for (let i = 0; i < iterations; i++) {
            const seed = Date.now() + i;
            seeds.push(seed);

            const result = await this.replayInRandomOrder(ops, seed);
            results.push(result);

            if (result.matched) {
                successfulReplays++;
            } else {
                failedReplays++;
            }
        }

        return {
            totalReplays: iterations,
            successfulReplays,
            failedReplays,
            seeds,
            results
        };
    }

    /**
     * Export divergence evidence when convergence fails
     */
    async exportDivergenceEvidence(
        ops: CausalOperation[],
        seed: number
    ): Promise<{
        canonicalOrder: CausalOperation[];
        randomOrder: CausalOperation[];
        canonicalState: Map<string, Value>;
        randomState: Map<string, Value>;
        diff: { added: string[]; removed: string[]; modified: string[] };
    }> {
        const nodeId = ops[0]?.clock.nodeId || 'divergence-export';

        // Canonical replay
        const canonicalStore = new StateStore(nodeId);
        for (const op of ops) {
            await canonicalStore.sync([op]);
        }
        const canonicalState = this.extractState(canonicalStore);

        // Random replay
        const shuffled = this.shuffleOperations(ops, seed);
        const randomStore = new StateStore(nodeId);
        for (const op of shuffled) {
            await randomStore.sync([op]);
        }
        const randomState = this.extractState(randomStore);

        // Compute diff
        const diff = await this.hasher.getStateDiff(canonicalState, randomState);

        return {
            canonicalOrder: ops,
            randomOrder: shuffled,
            canonicalState,
            randomState,
            diff
        };
    }

    /**
     * Get replay report
     */
    async getReplayReport(ops: CausalOperation[], samples: number = 100): Promise<{
        multipleReplays: {
            totalReplays: number;
            successfulReplays: number;
            failedReplays: number;
            seeds: number[];
            results: ReplayResult[];
        };
        recommendation: string;
    }> {
        const multipleReplays = await this.multipleReplays(ops, samples);

        let recommendation = '';
        if (multipleReplays.failedReplays === 0) {
            recommendation = `All ${samples} replays converged successfully.`;
        } else {
            recommendation = `${multipleReplays.failedReplays}/${samples} replays failed to converge. ` +
                `Use exportDivergenceEvidence() to investigate.`;
        }

        return {
            multipleReplays,
            recommendation
        };
    }
}
