/**
 * KAIRON - Operation Log Compactor
 * Prevents unbounded memory growth by compacting operation logs
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation, HLC, compareHLC } from '../types';

export interface Snapshot {
    id: string;
    timestamp: number;
    clock: HLC;
    state: Map<string, any>;
    operationsSince: number; // Number of operations compacted
}

export interface CompactionConfig {
    maxOperations: number; // Compact when log exceeds this
    maxAge: number; // Compact operations older than this (ms)
    snapshotInterval: number; // Create snapshot every N operations
    enableCompression?: boolean;
}

export class OperationLogCompactor {
    private config: CompactionConfig;
    private snapshots: Snapshot[] = [];
    private lastCompactionTime: number = Date.now();

    constructor(config: CompactionConfig) {
        this.config = {
            enableCompression: false,
            ...config
        };
    }

    /**
     * Check if compaction is needed
     */
    shouldCompact(operationCount: number, oldestOperationTime: number): boolean {
        const now = Date.now();

        // Check operation count limit
        if (operationCount > this.config.maxOperations) {
            return true;
        }

        // Check age limit
        if (oldestOperationTime > 0 && (now - oldestOperationTime) > this.config.maxAge) {
            return true;
        }

        // Check snapshot interval
        if (operationCount > 0 && operationCount % this.config.snapshotInterval === 0) {
            return true;
        }

        return false;
    }

    /**
     * Create a snapshot from current state
     */
    createSnapshot(
        operations: CausalOperation[],
        currentState: Map<string, any>,
        clock: HLC
    ): Snapshot {
        const snapshot: Snapshot = {
            id: `snapshot_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            timestamp: Date.now(),
            clock: { ...clock },
            state: new Map(currentState),
            operationsSince: operations.length
        };

        this.snapshots.push(snapshot);

        // Keep only last 10 snapshots
        if (this.snapshots.length > 10) {
            this.snapshots.shift();
        }

        return snapshot;
    }

    /**
     * Compact operations by removing old ones and creating snapshot
     */
    compact(
        operations: CausalOperation[],
        currentState: Map<string, any>,
        clock: HLC
    ): { snapshot: Snapshot; remainingOperations: CausalOperation[] } {
        const snapshot = this.createSnapshot(operations, currentState, clock);

        // Keep only operations after snapshot clock
        const remainingOperations = operations.filter(op =>
            compareHLC(op.clock, snapshot.clock) > 0
        );

        this.lastCompactionTime = Date.now();

        return { snapshot, remainingOperations };
    }

    /**
     * Restore state from snapshot
     */
    restoreFromSnapshot(snapshot: Snapshot): Map<string, any> {
        return new Map(snapshot.state);
    }

    /**
     * Get latest snapshot
     */
    getLatestSnapshot(): Snapshot | null {
        return this.snapshots.length > 0 ? this.snapshots[this.snapshots.length - 1] : null;
    }

    /**
     * Get snapshot by ID
     */
    getSnapshot(id: string): Snapshot | null {
        return this.snapshots.find(s => s.id === id) || null;
    }

    /**
     * List all snapshots
     */
    listSnapshots(): Snapshot[] {
        return [...this.snapshots];
    }

    /**
     * Delete old snapshots (keep last N)
     */
    cleanupSnapshots(keepCount: number = 5): void {
        if (this.snapshots.length > keepCount) {
            this.snapshots = this.snapshots.slice(-keepCount);
        }
    }
}




















