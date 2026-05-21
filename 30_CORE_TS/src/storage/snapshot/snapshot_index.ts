/**
 * KAIRON - Crash-Consistent Snapshot Index
 * Manages snapshot lifecycle with crash-consistency guarantees
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import * as fs from 'fs';
import * as path from 'path';
import { createHash } from 'crypto';
import { Value, HLC } from '../../types';

/**
 * Snapshot Metadata
 */
export interface SnapshotMetadata {
    id: string;
    timestamp: number;
    clock: HLC;
    stateHash: string;
    operationCount: number;
    byteSize: number;
    previousSnapshotId?: string;
}

/**
 * Snapshot Index Entry
 */
export interface SnapshotIndexEntry {
    metadata: SnapshotMetadata;
    filePath: string;
    verified: boolean;
}

/**
 * Recovery Point
 */
export interface RecoveryPoint {
    snapshotId: string;
    walSequence: bigint;
    stateHash: string;
}

/**
 * Snapshot Index
 * 
 * Provides:
 * - Atomic snapshot creation
 * - Crash-consistent indexing
 * - Recovery point tracking
 * - Checksum validation
 */
export class SnapshotIndex {
    private directory: string;
    private indexPath: string;
    private entries: SnapshotIndexEntry[] = [];
    private currentRecoveryPoint: RecoveryPoint | null = null;

    constructor(directory: string) {
        this.directory = directory;
        this.indexPath = path.join(directory, 'snapshot_index.json');
    }

    /**
     * Initialize the index
     */
    async init(): Promise<void> {
        if (!fs.existsSync(this.directory)) {
            fs.mkdirSync(this.directory, { recursive: true });
        }

        if (fs.existsSync(this.indexPath)) {
            const data = fs.readFileSync(this.indexPath, 'utf-8');
            const parsed = JSON.parse(data);
            this.entries = parsed.entries || [];
            this.currentRecoveryPoint = parsed.recoveryPoint || null;
        }
    }

    /**
     * Create a new snapshot atomically
     */
    async createSnapshot(
        state: Map<string, Value>,
        clock: HLC,
        operationCount: number
    ): Promise<SnapshotMetadata> {
        const id = `snap_${Date.now()}_${Math.random().toString(36).substring(2, 8)}`;
        const stateJson = JSON.stringify(this.serializeState(state));
        const stateHash = createHash('sha256').update(stateJson).digest('hex');
        const byteSize = Buffer.byteLength(stateJson, 'utf-8');

        const metadata: SnapshotMetadata = {
            id,
            timestamp: Date.now(),
            clock,
            stateHash,
            operationCount,
            byteSize,
            previousSnapshotId: this.entries.length > 0
                ? this.entries[this.entries.length - 1].metadata.id
                : undefined
        };

        // Write snapshot to temp file first (atomic)
        const tempPath = path.join(this.directory, `${id}.tmp`);
        const finalPath = path.join(this.directory, `${id}.snapshot`);

        fs.writeFileSync(tempPath, stateJson);
        fs.fsyncSync(fs.openSync(tempPath, 'r')); // Ensure durability

        // Rename (atomic on POSIX)
        fs.renameSync(tempPath, finalPath);

        // Add to index
        const entry: SnapshotIndexEntry = {
            metadata,
            filePath: finalPath,
            verified: true
        };
        this.entries.push(entry);

        // Persist index
        await this.persistIndex();

        return metadata;
    }

    /**
     * Set recovery point
     */
    async setRecoveryPoint(snapshotId: string, walSequence: bigint): Promise<void> {
        const entry = this.entries.find(e => e.metadata.id === snapshotId);
        if (!entry) throw new Error(`Snapshot ${snapshotId} not found`);

        this.currentRecoveryPoint = {
            snapshotId,
            walSequence,
            stateHash: entry.metadata.stateHash
        };

        await this.persistIndex();
    }

    /**
     * Get the current recovery point
     */
    getRecoveryPoint(): RecoveryPoint | null {
        return this.currentRecoveryPoint;
    }

    /**
     * Load a snapshot
     */
    async loadSnapshot(snapshotId: string): Promise<Map<string, Value> | null> {
        const entry = this.entries.find(e => e.metadata.id === snapshotId);
        if (!entry) return null;

        if (!fs.existsSync(entry.filePath)) return null;

        const data = fs.readFileSync(entry.filePath, 'utf-8');

        // Verify checksum
        const computedHash = createHash('sha256').update(data).digest('hex');
        if (computedHash !== entry.metadata.stateHash) {
            console.error(`[SnapshotIndex] Checksum mismatch for ${snapshotId}`);
            entry.verified = false;
            return null;
        }

        return this.deserializeState(JSON.parse(data));
    }

    /**
     * Get latest valid snapshot
     */
    getLatestSnapshot(): SnapshotMetadata | null {
        for (let i = this.entries.length - 1; i >= 0; i--) {
            if (this.entries[i].verified) {
                return this.entries[i].metadata;
            }
        }
        return null;
    }

    /**
     * Verify all snapshots
     */
    async verifyAll(): Promise<{ valid: number; invalid: number }> {
        let valid = 0;
        let invalid = 0;

        for (const entry of this.entries) {
            if (!fs.existsSync(entry.filePath)) {
                entry.verified = false;
                invalid++;
                continue;
            }

            const data = fs.readFileSync(entry.filePath, 'utf-8');
            const computedHash = createHash('sha256').update(data).digest('hex');

            if (computedHash === entry.metadata.stateHash) {
                entry.verified = true;
                valid++;
            } else {
                entry.verified = false;
                invalid++;
            }
        }

        await this.persistIndex();
        return { valid, invalid };
    }

    /**
     * Prune old snapshots, keeping N most recent
     */
    async prune(keepCount: number): Promise<number> {
        if (this.entries.length <= keepCount) return 0;

        const toRemove = this.entries.slice(0, this.entries.length - keepCount);
        let removed = 0;

        for (const entry of toRemove) {
            if (fs.existsSync(entry.filePath)) {
                fs.unlinkSync(entry.filePath);
                removed++;
            }
        }

        this.entries = this.entries.slice(-keepCount);
        await this.persistIndex();

        return removed;
    }

    // Private methods

    private async persistIndex(): Promise<void> {
        const data = JSON.stringify({
            entries: this.entries,
            recoveryPoint: this.currentRecoveryPoint
        }, null, 2);

        const tempPath = `${this.indexPath}.tmp`;
        fs.writeFileSync(tempPath, data);
        fs.renameSync(tempPath, this.indexPath);
    }

    private serializeState(state: Map<string, Value>): Record<string, Value> {
        const obj: Record<string, Value> = {};
        for (const [key, value] of state) {
            obj[key] = value;
        }
        return obj;
    }

    private deserializeState(obj: Record<string, Value>): Map<string, Value> {
        return new Map(Object.entries(obj));
    }
}
