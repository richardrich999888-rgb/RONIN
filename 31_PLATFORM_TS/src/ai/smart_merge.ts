/**
 * KAIRON Platform - Smart Merge
 * Intelligent merge strategies using AI
 */

import { Value, HLC } from '@kairon/core';
import { ConflictPredictor } from './conflict_predictor';

export interface MergeContext {
    key: string;
    local: Value;
    remote: Value;
    localClock: HLC;
    remoteClock: HLC;
    history?: Value[];
}

export class SmartMerge {
    private predictor: ConflictPredictor;

    constructor(predictor: ConflictPredictor) {
        this.predictor = predictor;
    }

    /**
     * Smart merge with AI assistance
     */
    async smartMerge(context: MergeContext): Promise<Value> {
        // Get suggested strategy
        const strategy = await this.predictor.suggestMergeStrategy({
            key: context.key,
            local: context.local,
            remote: context.remote,
            localClock: context.localClock,
            remoteClock: context.remoteClock,
        });

        // Perform merge based on strategy
        switch (strategy) {
            case 'lww':
                return this.lastWriteWins(context);
            case 'merge':
                return this.intelligentMerge(context);
            default:
                return this.lastWriteWins(context);
        }
    }

    /**
     * Intelligent merge (beyond simple LWW)
     */
    private async intelligentMerge(context: MergeContext): Promise<Value> {
        const localType = context.local.type;
        const remoteType = context.remote.type;

        // Type-specific merge strategies
        if (localType === 'map' && remoteType === 'map') {
            return this.mergeMaps(context.local, context.remote);
        }

        if (localType === 'list' && remoteType === 'list') {
            return this.mergeLists(context.local, context.remote);
        }

        if (localType === 'scalar' && remoteType === 'scalar') {
            return this.mergeScalars(context);
        }

        // Default to last write wins
        return this.lastWriteWins(context);
    }

    /**
     * Last write wins
     */
    private lastWriteWins(context: MergeContext): Value {
        // Compare clocks
        const localTime = context.localClock.wallTime;
        const remoteTime = context.remoteClock.wallTime;

        if (localTime > remoteTime) {
            return context.local;
        } else if (remoteTime > localTime) {
            return context.remote;
        } else {
            // Same time, compare logical
            if (context.localClock.logical > context.remoteClock.logical) {
                return context.local;
            } else {
                return context.remote;
            }
        }
    }

    /**
     * Merge maps intelligently
     */
    private mergeMaps(local: Value, remote: Value): Value {
        if (local.type !== 'map' || remote.type !== 'map') {
            throw new Error('Both values must be maps');
        }

        const merged = new Map<string, Value>();

        // Add all local entries
        for (const [key, value] of local.entries) {
            merged.set(key, value);
        }

        // Merge remote entries
        for (const [key, remoteValue] of remote.entries) {
            if (merged.has(key)) {
                // Conflict - use remote (could be smarter)
                merged.set(key, remoteValue);
            } else {
                merged.set(key, remoteValue);
            }
        }

        return {
            type: 'map',
            entries: merged,
        } as Value;
    }

    /**
     * Merge lists intelligently
     */
    private mergeLists(local: Value, remote: Value): Value {
        if (local.type !== 'list' || remote.type !== 'list') {
            throw new Error('Both values must be lists');
        }

        // Union of lists (remove duplicates)
        const merged = new Set<string>();
        const elements: Value[] = [];

        for (const element of local.elements) {
            const key = JSON.stringify(element);
            if (!merged.has(key)) {
                merged.add(key);
                elements.push(element);
            }
        }

        for (const element of remote.elements) {
            const key = JSON.stringify(element);
            if (!merged.has(key)) {
                merged.add(key);
                elements.push(element);
            }
        }

        return {
            type: 'list',
            elements,
        } as Value;
    }

    /**
     * Merge scalars intelligently
     */
    private mergeScalars(context: MergeContext): Value {
        const local = context.local as any;
        const remote = context.remote as any;

        // For numbers, use max
        if (typeof local.value === 'number' && typeof remote.value === 'number') {
            return {
                type: 'scalar',
                value: Math.max(local.value, remote.value),
            } as Value;
        }

        // For strings, concatenate
        if (typeof local.value === 'string' && typeof remote.value === 'string') {
            return {
                type: 'scalar',
                value: `${local.value} | ${remote.value}`,
            } as Value;
        }

        // Default to last write wins
        return this.lastWriteWins(context);
    }
}





















