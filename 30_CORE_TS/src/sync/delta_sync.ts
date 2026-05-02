/**
 * KAIRON - Delta Sync
 * Efficient partial state exchange
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { HLC, compareHLC } from '../types';
import { createGzip, createGunzip } from 'zlib';
import { promisify } from 'util';

const gzip = promisify(createGzip);
const gunzip = promisify(createGunzip);

// ═══════════════════════════════════════════════════════════════════════════════
//TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface DeltaInfo {
    operations: CausalOperation[];
    fromClock: HLC;
    toClock: HLC;
    size: number;
    compressed: boolean;
}

export interface SyncResult {
    applied: number;
    clock: HLC;
}

export interface DeltaSyncConfig {
    compressionThreshold: number; // bytes
    maxDeltaSize: number;          // max operations per delta
    compressionLevel: number;     // 1-9
}

// ═══════════════════════════════════════════════════════════════════════════════
// DELTA SYNC
// ═══════════════════════════════════════════════════════════════════════════════

export class DeltaSync {
    private config: Required<DeltaSyncConfig>;

    constructor(config: Partial<DeltaSyncConfig> = {}) {
        this.config = {
            compressionThreshold: config.compressionThreshold ?? 1024, // 1KB
            maxDeltaSize: config.maxDeltaSize ?? 1000,
            compressionLevel: config.compressionLevel ?? 6
        };
    }

    /**
     * Compute delta between local and remote clocks
     */
    async computeDelta(
        localClock: HLC,
        remoteClock: HLC,
        getAllOperations: (since: HLC) => Promise<CausalOperation[]>
    ): Promise<DeltaInfo> {
        // Get all operations since remote clock
        const operations = await getAllOperations(remoteClock);

        // Limit delta size
        const limitedOps = operations.slice(0, this.config.maxDeltaSize);

        // Calculate size
        const size = JSON.stringify(limitedOps).length;

        return {
            operations: limitedOps,
            fromClock: remoteClock,
            toClock: localClock,
            size,
            compressed: false
        };
    }

    /**
     * Apply delta to local state
     */
    async applyDelta(
        delta: DeltaInfo,
        applyOperations: (ops: CausalOperation[]) => Promise<SyncResult>
    ): Promise<SyncResult> {
        // Decompress if needed
        let operations = delta.operations;
        if (delta.compressed) {
            operations = await this.decompressDelta(delta);
        }

        // Apply operations
        return await applyOperations(operations);
    }

    /**
     * Compress delta if size exceeds threshold
     */
    async compressDelta(delta: CausalOperation[]): Promise<Buffer> {
        const json = JSON.stringify(delta);
        const buffer = Buffer.from(json, 'utf-8');

        if (buffer.length < this.config.compressionThreshold) {
            return buffer;
        }

        // Use gzip compression
        return await this.gzipCompress(buffer);
    }

    /**
     * Decompress delta
     */
    private async decompressDelta(delta: DeltaInfo): Promise<CausalOperation[]> {
        // In production, delta.operations would be Buffer
        // For now, assume already decompressed
        return delta.operations;
    }

    /**
     * Gzip compress buffer
     */
    private async gzipCompress(buffer: Buffer): Promise<Buffer> {
        return new Promise((resolve, reject) => {
            const chunks: Buffer[] = [];
            const gzip = createGzip({ level: this.config.compressionLevel });

            gzip.on('data', (chunk) => chunks.push(chunk));
            gzip.on('end', () => resolve(Buffer.concat(chunks)));
            gzip.on('error', reject);

            gzip.write(buffer);
            gzip.end();
        });
    }

    /**
     * Gzip decompress buffer
     */
    private async gzipDecompress(buffer: Buffer): Promise<Buffer> {
        return new Promise((resolve, reject) => {
            const chunks: Buffer[] = [];
            const gunzip = createGunzip();

            gunzip.on('data', (chunk) => chunks.push(chunk));
            gunzip.on('end', () => resolve(Buffer.concat(chunks)));
            gunzip.on('error', reject);

            gunzip.write(buffer);
            gunzip.end();
        });
    }

    /**
     * Compute compression ratio
     */
    async getCompressionRatio(delta: CausalOperation[]): Promise<number> {
        const uncompressed = Buffer.from(JSON.stringify(delta), 'utf-8');
        const compressed = await this.compressDelta(delta);

        return compressed.length / uncompressed.length;
    }

    /**
     * Batch deltas for efficient transmission
     */
    batchDeltas(deltas: DeltaInfo[], maxBatchSize: number): DeltaInfo[][] {
        const batches: DeltaInfo[][] = [];
        let currentBatch: DeltaInfo[] = [];
        let currentSize = 0;

        for (const delta of deltas) {
            if (currentSize + delta.size > maxBatchSize && currentBatch.length > 0) {
                batches.push(currentBatch);
                currentBatch = [];
                currentSize = 0;
            }

            currentBatch.push(delta);
            currentSize += delta.size;
        }

        if (currentBatch.length > 0) {
            batches.push(currentBatch);
        }

        return batches;
    }

    /**
     * Verify delta consistency
     */
    verifyDelta(delta: DeltaInfo): { valid: boolean; reason?: string } {
        // Check operations are in causal order
        for (let i = 1; i < delta.operations.length; i++) {
            const prev = delta.operations[i - 1];
            const curr = delta.operations[i];

            if (compareHLC(curr.clock, prev.clock) < 0) {
                return {
                    valid: false,
                    reason: `Operations not in causal order: ${curr.id} before ${prev.id}`
                };
            }
        }

        // Check from/to clocks
        if (delta.operations.length > 0) {
            const firstOp = delta.operations[0];
            const lastOp = delta.operations[delta.operations.length - 1];

            if (compareHLC(firstOp.clock, delta.fromClock) <= 0) {
                return {
                    valid: false,
                    reason: 'First operation clock is not after fromClock'
                };
            }

            if (compareHLC(lastOp.clock, delta.toClock) > 0) {
                return {
                    valid: false,
                    reason: 'Last operation clock is after toClock'
                };
            }
        }

        return { valid: true };
    }

    /**
     * Get statistics
     */
    getStats(): {
        compressionThreshold: number;
        maxDeltaSize: number;
        compressionLevel: number;
    } {
        return {
            compressionThreshold: this.config.compressionThreshold,
            maxDeltaSize: this.config.maxDeltaSize,
            compressionLevel: this.config.compressionLevel
        };
    }
}
