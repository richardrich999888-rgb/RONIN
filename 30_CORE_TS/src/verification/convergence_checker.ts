/**
 * KAIRON - Convergence Checker
 * Prove CRDT convergence properties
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

export interface ConvergenceResult {
    converged: boolean;
    permutations: number;
    uniqueStates: number;
    finalHashes: string[];
    divergentPermutations?: number[];
}

// ═══════════════════════════════════════════════════════════════════════════════
// CONVERGENCE CHECKER
// ═══════════════════════════════════════════════════════════════════════════════

export class ConvergenceChecker {
    private hasher: StateHasher;

    constructor() {
        this.hasher = new StateHasher();
    }

    /**
     * Verify CRDT convergence by testing all permutations
     */
    async verifyCRDTConvergence(ops: CausalOperation[]): Promise<ConvergenceResult> {
        if (ops.length === 0) {
            return {
                converged: true,
                permutations: 0,
                uniqueStates: 0,
                finalHashes: []
            };
        }

        // For small sets, test all permutations
        if (ops.length <= 7) {
            return await this.testAllPermutations(ops);
        }

        // For larger sets, use QuickCheck-style random sampling
        return await this.quickCheckConvergence(ops, 1000);
    }

    /**
     * Test all permutations of operations (small sets only)
     */
    async testAllPermutations(ops: CausalOperation[]): Promise<ConvergenceResult> {
        const permutations = this.generatePermutations(ops);
        const hashes: string[] = [];
        const divergentPermutations: number[] = [];

        for (let i = 0; i < permutations.length; i++) {
            const perm = permutations[i];
            const hash = await this.replayAndHash(perm);
            hashes.push(hash);

            if (i > 0 && hash !== hashes[0]) {
                divergentPermutations.push(i);
            }
        }

        const uniqueHashes = new Set(hashes);

        return {
            converged: uniqueHashes.size === 1,
            permutations: permutations.length,
            uniqueStates: uniqueHashes.size,
            finalHashes: Array.from(uniqueHashes),
            divergentPermutations: divergentPermutations.length > 0 ? divergentPermutations : undefined
        };
    }

    /**
     * QuickCheck-style random sampling for large sets
     */
    async quickCheckConvergence(ops: CausalOperation[], samples: number): Promise<ConvergenceResult> {
        const hashes: string[] = [];
        const divergentSamples: number[] = [];

        for (let i = 0; i < samples; i++) {
            // Shuffle operations (respecting causal dependencies)
            const shuffled = this.shuffleRespectingDeps(ops, i);
            const hash = await this.replayAndHash(shuffled);
            hashes.push(hash);

            if (i > 0 && hash !== hashes[0]) {
                divergentSamples.push(i);
            }
        }

        const uniqueHashes = new Set(hashes);

        return {
            converged: uniqueHashes.size === 1,
            permutations: samples,
            uniqueStates: uniqueHashes.size,
            finalHashes: Array.from(uniqueHashes),
            divergentPermutations: divergentSamples.length > 0 ? divergentSamples : undefined
        };
    }

    /**
     * Replay operations and compute state hash
     */
    private async replayAndHash(ops: CausalOperation[]): Promise<string> {
        const nodeId = ops[0]?.clock.nodeId || 'convergence-check';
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
     * Generate all permutations of operations
     */
    private generatePermutations(ops: CausalOperation[]): CausalOperation[][] {
        if (ops.length === 0) return [[]];
        if (ops.length === 1) return [ops];

        const permutations: CausalOperation[][] = [];

        for (let i = 0; i < ops.length; i++) {
            const rest = [...ops.slice(0, i), ...ops.slice(i + 1)];
            const restPerms = this.generatePermutations(rest);

            for (const perm of restPerms) {
                permutations.push([ops[i], ...perm]);
            }
        }

        return permutations;
    }

    /**
     * Shuffle operations while respecting causal dependencies (Topological Sort).
     * This ensures that if A -> B, A always appears before B in the shuffled list.
     */
    private shuffleRespectingDeps(ops: CausalOperation[], seed: number): CausalOperation[] {
        // 1. Build Dependency Graph
        const adj = new Map<string, string[]>();
        const inDegree = new Map<string, number>();
        const opMap = new Map<string, CausalOperation>();

        ops.forEach(op => {
            opMap.set(op.id, op);
            inDegree.set(op.id, 0);
            adj.set(op.id, []);
        });

        ops.forEach(op => {
            // If op depends on prev, add edge prev -> op
            if (op.deps && op.deps.length > 0) {
                op.deps.forEach(depId => {
                    if (opMap.has(depId)) {
                        adj.get(depId)?.push(op.id);
                        inDegree.set(op.id, (inDegree.get(op.id) || 0) + 1);
                    }
                });
            }
        });

        // 2. Kahn's Algorithm with Randomized Queue
        const result: CausalOperation[] = [];
        let queue: string[] = [];

        // Init queue with nodes having in-degree 0
        inDegree.forEach((degree, id) => {
            if (degree === 0) queue.push(id);
        });

        // Deterministic PRNG
        let random = seed;
        const nextRandom = () => {
            random = (random * 1103515245 + 12345) & 0x7fffffff;
            return random;
        };

        while (queue.length > 0) {
            // Randomly pick one from the available 'frontier'
            const randIndex = nextRandom() % queue.length;
            const currentId = queue[randIndex];

            // Remove specific element
            queue.splice(randIndex, 1);

            result.push(opMap.get(currentId)!);

            const neighbors = adj.get(currentId) || [];
            neighbors.forEach(neighbor => {
                inDegree.set(neighbor, (inDegree.get(neighbor) || 0) - 1);
                if (inDegree.get(neighbor) === 0) {
                    queue.push(neighbor);
                }
            });
        }

        // If cycle detected or not all ops processed (should not happen in valid Causal Graph)
        if (result.length !== ops.length) {
            console.warn("Cycle detected or disconnected graph in shuffle, falling back to original order");
            return ops;
        }

        return result;
    }

    /**
     * Get convergence report with recommendations
     */
    async getConvergenceReport(ops: CausalOperation[]): Promise<{
        result: ConvergenceResult;
        recommendation: string;
    }> {
        const result = await this.verifyCRDTConvergence(ops);

        let recommendation = '';
        if (result.converged) {
            recommendation = `CRDT converged successfully across ${result.permutations} permutations.`;
        } else {
            recommendation = `CRDT did NOT converge. Found ${result.uniqueStates} unique final states. ` +
                `Divergence detected in ${result.divergentPermutations?.length || 0} permutations.`;
        }

        return {
            result,
            recommendation
        };
    }
}
