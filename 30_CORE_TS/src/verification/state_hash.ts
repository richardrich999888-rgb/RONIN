/**
 * KAIRON - State Hash
 * Deterministic state hashing for verification
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value } from '../types';
import { createHash } from 'crypto';

// ═══════════════════════════════════════════════════════════════════════════════
// STATE HASHER
// ═══════════════════════════════════════════════════════════════════════════════

export class StateHasher {
    /**
     * Hash entire state deterministically
     */
    async hashState(state: Map<string, Value>): Promise<string> {
        // Sort keys for determinism
        const sortedKeys = Array.from(state.keys()).sort();

        const hash = createHash('sha256');

        for (const key of sortedKeys) {
            const value = state.get(key);
            if (value) {
                const valueHash = await this.hashValue(value);
                hash.update(`${key}:${valueHash}`);
            }
        }

        return hash.digest('hex');
    }

    /**
     * Hash a single value deterministically
     */
    async hashValue(value: Value): Promise<string> {
        const canonical = this.canonicalize(value);
        const hash = createHash('sha256');
        hash.update(canonical);
        return hash.digest('hex');
    }

    /**
     * Canonicalize a value for deterministic hashing
     */
    private canonicalize(value: Value): string {
        switch (value.type) {
            case 'scalar':
                return JSON.stringify({ type: 'scalar', value: value.value });

            case 'list':
                const elements = value.elements.map(el => this.canonicalize(el));
                return JSON.stringify({ type: 'list', elements });

            case 'map':
                // Sort map keys for determinism
                const sortedEntries = Array.from(value.entries.entries())
                    .sort(([k1], [k2]) => k1.localeCompare(k2))
                    .map(([k, v]) => [k, this.canonicalize(v)]);
                return JSON.stringify({ type: 'map', entries: sortedEntries });

            case 'null':
                return JSON.stringify({ type: 'null' });

            case 'tensor':
                return JSON.stringify({
                    type: 'tensor',
                    shape: value.shape,
                    data: Array.from(value.data),
                    dtype: value.dtype
                });

            case 'document':
                const sortedFields = Array.from(value.fields.entries())
                    .sort(([k1], [k2]) => k1.localeCompare(k2))
                    .map(([k, v]) => [k, this.canonicalize(v)]);
                return JSON.stringify({
                    type: 'document',
                    schema: value.schema,
                    fields: sortedFields,
                    version: value.version
                });

            case 'function':
                return JSON.stringify({
                    type: 'function',
                    params: value.params,
                    body: value.body
                });

            case 'capability':
                return JSON.stringify({
                    type: 'capability',
                    cap: value.cap
                });

            case 'causal_ref':
                return JSON.stringify({
                    type: 'causal_ref',
                    ref: value.ref
                });

            default:
                return JSON.stringify(value);
        }
    }

    /**
     * Compare two states by hash
     */
    async compareStates(state1: Map<string, Value>, state2: Map<string, Value>): Promise<boolean> {
        const hash1 = await this.hashState(state1);
        const hash2 = await this.hashState(state2);
        return hash1 === hash2;
    }

    /**
     * Get state diff (keys that differ)
     */
    async getStateDiff(state1: Map<string, Value>, state2: Map<string, Value>): Promise<{
        added: string[];
        removed: string[];
        modified: string[];
    }> {
        const keys1 = new Set(state1.keys());
        const keys2 = new Set(state2.keys());

        const added: string[] = [];
        const removed: string[] = [];
        const modified: string[] = [];

        // Find added and modified
        for (const key of keys2) {
            if (!keys1.has(key)) {
                added.push(key);
            } else {
                const value1 = state1.get(key)!;
                const value2 = state2.get(key)!;
                const hash1 = await this.hashValue(value1);
                const hash2 = await this.hashValue(value2);
                if (hash1 !== hash2) {
                    modified.push(key);
                }
            }
        }

        // Find removed
        for (const key of keys1) {
            if (!keys2.has(key)) {
                removed.push(key);
            }
        }

        return { added, removed, modified };
    }
}
