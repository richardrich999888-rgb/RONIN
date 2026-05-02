/**
 * KAIRON - Log Store
 * Dedicated append-only operation log
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { HLC, compareHLC } from '../types';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface LogStoreConfig {
    maxLogSize: number;       // Maximum operations to keep
    compactionThreshold: number; // Trigger compaction when log exceeds this
    enableIndex: boolean;     // Enable key-based indexing
}

export interface LogEntry {
    operation: CausalOperation;
    offset: number;           // Position in log
    timestamp: number;        //When added to log
}

// ═══════════════════════════════════════════════════════════════════════════════
// LOG STORE
// ═══════════════════════════════════════════════════════════════════════════════

export class LogStore {
    private config: Required<LogStoreConfig>;
    private log: LogEntry[] = [];
    private keyIndex: Map<string, number[]> = new Map(); // key -> offsets
    private opIdIndex: Map<string, number> = new Map();   // opId -> offset

    constructor(config: Partial<LogStoreConfig> = {}) {
        this.config = {
            maxLogSize: config.maxLogSize ?? 100000,
            compactionThreshold: config.compactionThreshold ?? 80000,
            enableIndex: config.enableIndex ?? true
        };
    }

    /**
     * Append operation to log
     */
    async append(op: CausalOperation): Promise<number> {
        const offset = this.log.length;
        const timestamp = Date.now();

        const entry: LogEntry = {
            operation: op,
            offset,
            timestamp
        };

        this.log.push(entry);

        // Update indexes
        if (this.config.enableIndex) {
            this.updateIndexes(op, offset);
        }

        // Check compaction
        if (this.log.length >= this.config.compactionThreshold) {
            await this.compact();
        }

        return offset;
    }

    /**
     * Get operation by offset
     */
    async getByOffset(offset: number): Promise<CausalOperation | null> {
        const entry = this.log[offset];
        return entry ? entry.operation : null;
    }

    /**
     * Get operation by ID
     */
    async getById(opId: string): Promise<CausalOperation | null> {
        const offset = this.opIdIndex.get(opId);
        if (offset === undefined) {
            return null;
        }
        return await this.getByOffset(offset);
    }

    /**
     * Get operations for key
     */
    async getByKey(key: string): Promise<CausalOperation[]> {
        if (!this.config.enableIndex) {
            // Linear scan
            return this.log
                .filter(entry => entry.operation.key === key)
                .map(entry => entry.operation);
        }

        const offsets = this.keyIndex.get(key) || [];
        const operations: CausalOperation[] = [];

        for (const offset of offsets) {
            const op = await this.getByOffset(offset);
            if (op) {
                operations.push(op);
            }
        }

        return operations;
    }

    /**
     * Get operations since clock
     */
    async getSince(clock: HLC): Promise<CausalOperation[]> {
        const operations: CausalOperation[] = [];

        for (const entry of this.log) {
            if (compareHLC(entry.operation.clock, clock) > 0) {
                operations.push(entry.operation);
            }
        }

        return operations;
    }

    /**
     * Get operations in range
     */
    async getRange(startOffset: number, endOffset: number): Promise<CausalOperation[]> {
        const operations: CausalOperation[] = [];

        for (let i = startOffset; i <= endOffset && i < this.log.length; i++) {
            operations.push(this.log[i].operation);
        }

        return operations;
    }

    /**
     * Get all operations
     */
    async getAll(): Promise<CausalOperation[]> {
        return this.log.map(entry => entry.operation);
    }

    /**
     * Compact log
     */
    async compact(): Promise<number> {
        const targetSize = Math.floor(this.config.maxLogSize * 0.8);
        const toRemove = this.log.length - targetSize;

        if (toRemove <= 0) {
            return 0;
        }

        // Remove oldest entries
        const removed = this.log.splice(0, toRemove);

        // Rebuild indexes
        if (this.config.enableIndex) {
            this.rebuildIndexes();
        }

        return removed.length;
    }

    /**
     * Truncate log at offset
     */
    async truncate(offset: number): Promise<number> {
        if (offset >= this.log.length) {
            return 0;
        }

        const removed = this.log.length - offset;
        this.log = this.log.slice(0, offset);

        // Rebuild indexes
        if (this.config.enableIndex) {
            this.rebuildIndexes();
        }

        return removed;
    }

    /**
     * Clear entire log
     */
    async clear(): Promise<void> {
        this.log = [];
        this.keyIndex.clear();
        this.opIdIndex.clear();
    }

    /**
     * Update indexes for operation
     */
    private updateIndexes(op: CausalOperation, offset: number): void {
        // Update key index
        const offsets = this.keyIndex.get(op.key) || [];
        offsets.push(offset);
        this.keyIndex.set(op.key, offsets);

        // Update operation ID index
        this.opIdIndex.set(op.id, offset);
    }

    /**
     * Rebuild all indexes
     */
    private rebuildIndexes(): void {
        this.keyIndex.clear();
        this.opIdIndex.clear();

        for (let i = 0; i < this.log.length; i++) {
            const op = this.log[i].operation;
            this.updateIndexes(op, i);
        }
    }

    /**
     * Get log size
     */
    size(): number {
        return this.log.length;
    }

    /**
     * Check if log needs compaction
     */
    needsCompaction(): boolean {
        return this.log.length >= this.config.compactionThreshold;
    }

    /**
     * Get log statistics
     */
    getStats(): {
        totalEntries: number;
        indexedKeys: number;
        indexedOperations: number;
        oldestTimestamp?: number;
        newestTimestamp?: number;
        avgEntrySize: number;
    } {
        let oldest: number | undefined;
        let newest: number | undefined;
        let totalSize = 0;

        for (const entry of this.log) {
            if (!oldest || entry.timestamp < oldest) {
                oldest = entry.timestamp;
            }
            if (!newest || entry.timestamp > newest) {
                newest = entry.timestamp;
            }
            totalSize += JSON.stringify(entry.operation).length;
        }

        return {
            totalEntries: this.log.length,
            indexedKeys: this.keyIndex.size,
            indexedOperations: this.opIdIndex.size,
            oldestTimestamp: oldest,
            newestTimestamp: newest,
            avgEntrySize: this.log.length > 0 ? totalSize / this.log.length : 0
        };
    }

    /**
     * Export log to array
     */
    async export(): Promise<LogEntry[]> {
        return [...this.log];
    }

    /**
     * Import log from array
     */
    async import(entries: LogEntry[]): Promise<void> {
        this.log = [...entries];

        // Rebuild indexes
        if (this.config.enableIndex) {
            this.rebuildIndexes();
        }
    }
}
