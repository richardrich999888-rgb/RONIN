/**
 * KAIRON - Snapshot Store
 * Point-in-time snapshot management
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HLC } from '../types';
import { Value } from '../types';
import { CausalOperation } from '../runtime';
import { createHash } from 'crypto';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface Snapshot {
    id: string;
    clock: HLC;
    state: Map<string, { value: Value; clock: HLC }>;
    operations: CausalOperation[];
    createdAt: number;
    hash: string;
}

export interface SnapshotMetadata {
    id: string;
    clock: HLC;
    createdAt: number;
    stateCount: number;
    operationCount: number;
    sizeBytes: number;
    hash: string;
}

export interface SnapshotConfig {
    maxSnapshots: number;
    compressionEnabled: boolean;
    autoSnapshotInterval?: number; // milliseconds
    snapshotThreshold?: number;     // operations since last snapshot
}

// ═══════════════════════════════════════════════════════════════════════════════
// SNAPSHOT STORE
// ═══════════════════════════════════════════════════════════════════════════════

export class SnapshotStore {
    private config: Required<SnapshotConfig>;
    private snapshots: Map<string, Snapshot> = new Map();
    private autoSnapshotTimer: NodeJS.Timeout | null = null;
    private operationsSinceSnapshot: number = 0;

    constructor(config: Partial<SnapshotConfig> = {}) {
        this.config = {
            maxSnapshots: config.maxSnapshots ?? 10,
            compressionEnabled: config.compressionEnabled ?? true,
            autoSnapshotInterval: config.autoSnapshotInterval ?? 0,
            snapshotThreshold: config.snapshotThreshold ?? 1000
        };
    }

    /**
     * Create a snapshot
     */
    async createSnapshot(
        state: Map<string, { value: Value; clock: HLC }>,
        operations: CausalOperation[],
        clock: HLC
    ): Promise<Snapshot> {
        const id = this.generateSnapshotId(clock);
        const createdAt = Date.now();

        // Clone state and operations
        const stateCopy = new Map(state);
        const opsCopy = [...operations];

        // Compute hash
        const hash = this.computeSnapshotHash(stateCopy, clock);

        const snapshot: Snapshot = {
            id,
            clock,
            state: stateCopy,
            operations: opsCopy,
            createdAt,
            hash
        };

        // Store snapshot
        this.snapshots.set(id, snapshot);

        // Enforce max snapshots limit
        await this.enforceSnapshotLimit();

        // Reset operation counter
        this.operationsSinceSnapshot = 0;

        return snapshot;
    }

    /**
     * Restore from snapshot
     */
    async restoreSnapshot(snapshotId: string): Promise<{
        state: Map<string, { value: Value; clock: HLC }>;
        operations: CausalOperation[];
        clock: HLC;
    } | null> {
        const snapshot = this.snapshots.get(snapshotId);
        if (!snapshot) {
            return null;
        }

        // Verify snapshot integrity
        const isValid = await this.verifySnapshot(snapshot);
        if (!isValid) {
            throw new Error(`Snapshot ${snapshotId} failed integrity check`);
        }

        return {
            state: new Map(snapshot.state),
            operations: [...snapshot.operations],
            clock: snapshot.clock
        };
    }

    /**
     * Get latest snapshot
     */
    getLatestSnapshot(): Snapshot | null {
        if (this.snapshots.size === 0) {
            return null;
        }

        // Find snapshot with latest clock
        let latest: Snapshot | null = null;
        for (const snapshot of this.snapshots.values()) {
            if (!latest || snapshot.clock.wallTime > latest.clock.wallTime) {
                latest = snapshot;
            }
        }

        return latest;
    }

    /**
     * Get snapshot metadata
     */
    getSnapshotMetadata(snapshotId: string): SnapshotMetadata | null {
        const snapshot = this.snapshots.get(snapshotId);
        if (!snapshot) {
            return null;
        }

        return {
            id: snapshot.id,
            clock: snapshot.clock,
            createdAt: snapshot.createdAt,
            stateCount: snapshot.state.size,
            operationCount: snapshot.operations.length,
            sizeBytes: JSON.stringify(snapshot).length,
            hash: snapshot.hash
        };
    }

    /**
     * List all snapshots
     */
    listSnapshots(): SnapshotMetadata[] {
        const metadata: SnapshotMetadata[] = [];

        for (const snapshot of this.snapshots.values()) {
            const meta = this.getSnapshotMetadata(snapshot.id);
            if (meta) {
                metadata.push(meta);
            }
        }

        // Sort by creation time (newest first)
        return metadata.sort((a, b) => b.createdAt - a.createdAt);
    }

    /**
     * Delete snapshot
     */
    async deleteSnapshot(snapshotId: string): Promise<boolean> {
        return this.snapshots.delete(snapshotId);
    }

    /**
     * Delete old snapshots beyond limit
     */
    private async enforceSnapshotLimit(): Promise<void> {
        if (this.snapshots.size <= this.config.maxSnapshots) {
            return;
        }

        // Get snapshots sorted by creation time
        const sorted = Array.from(this.snapshots.values())
            .sort((a, b) => a.createdAt - b.createdAt);

        // Delete oldest snapshots
        const toDelete = sorted.slice(0, sorted.length - this.config.maxSnapshots);
        for (const snapshot of toDelete) {
            this.snapshots.delete(snapshot.id);
        }
    }

    /**
     * Verify snapshot integrity
     */
    private async verifySnapshot(snapshot: Snapshot): Promise<boolean> {
        const computedHash = this.computeSnapshotHash(snapshot.state, snapshot.clock);
        return computedHash === snapshot.hash;
    }

    /**
     * Compute snapshot hash
     */
    private computeSnapshotHash(
        state: Map<string, { value: Value; clock: HLC }>,
        clock: HLC
    ): string {
        const stateObj: any[] = [];
        for (const [key, entry] of state.entries()) {
            stateObj.push({ key, value: entry.value, clock: entry.clock });
        }

        const canonical = {
            state: stateObj.sort((a, b) => a.key.localeCompare(b.key)),
            clock
        };

        const hash = createHash('sha256');
        hash.update(JSON.stringify(canonical));
        return hash.digest('hex');
    }

    /**
     * Generate snapshot ID
     */
    private generateSnapshotId(clock: HLC): string {
        return `snapshot-${clock.wallTime}-${clock.logical}-${clock.nodeId}`;
    }

    /**
     * Record operation (for auto-snapshot threshold)
     */
    recordOperation(): void {
        this.operationsSinceSnapshot++;

        // Check if threshold reached
        if (this.config.snapshotThreshold > 0 &&
            this.operationsSinceSnapshot >= this.config.snapshotThreshold) {
            // Trigger auto-snapshot (caller must implement)
        }
    }

    /**
     * Start auto-snapshot timer
     */
    startAutoSnapshot(
        callback: () => Promise<void>
    ): void {
        if (this.config.autoSnapshotInterval <= 0) {
            return;
        }

        this.autoSnapshotTimer = setInterval(() => {
            callback().catch(err => {
                console.error('Auto-snapshot failed:', err);
            });
        }, this.config.autoSnapshotInterval);
    }

    /**
     * Stop auto-snapshot timer
     */
    stopAutoSnapshot(): void {
        if (this.autoSnapshotTimer) {
            clearInterval(this.autoSnapshotTimer);
            this.autoSnapshotTimer = null;
        }
    }

    /**
     * Get statistics
     */
    getStats(): {
        snapshotCount: number;
        operationsSinceSnapshot: number;
        oldestSnapshot?: number;
        newestSnapshot?: number;
        totalSizeBytes: number;
    } {
        let totalSize = 0;
        let oldest: number | undefined;
        let newest: number | undefined;

        for (const snapshot of this.snapshots.values()) {
            totalSize += JSON.stringify(snapshot).length;

            if (!oldest || snapshot.createdAt < oldest) {
                oldest = snapshot.createdAt;
            }
            if (!newest || snapshot.createdAt > newest) {
                newest = snapshot.createdAt;
            }
        }

        return {
            snapshotCount: this.snapshots.size,
            operationsSinceSnapshot: this.operationsSinceSnapshot,
            oldestSnapshot: oldest,
            newestSnapshot: newest,
            totalSizeBytes: totalSize
        };
    }
}
