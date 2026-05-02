/**
 * KAIRON Core - AVEG Sovereign Arena
 * Zero-copy memory arena for high-performance CRDT operations
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface ArenaConfig {
    /** Arena size in bytes (default: 64MB; use 1GB only when explicitly needed) */
    sizeBytes?: number;
    /** Slab size for allocations (default: 4KB; must be power of 2, >= 256) */
    slabSizeBytes?: number;
}

const DEFAULT_SIZE_BYTES = 64 * 1024 * 1024; // 64MB
const DEFAULT_SLAB_SIZE_BYTES = 4096;
const MIN_SLAB_SIZE = 256;
const MAX_ARENA_SIZE = 1024 * 1024 * 1024; // 1GB cap for TS runtime

function isPowerOfTwo(n: number): boolean {
    return n > 0 && (n & (n - 1)) === 0;
}

interface Slab {
    buffer: Uint8Array;
    offset: number;
}

/**
 * AVEG Sovereign Arena
 * Pre-allocated memory arena for zero-copy operations
 * Eliminates garbage collection pauses for real-time performance
 */
export class AVEGArena {
    private config: Required<ArenaConfig>;
    private buffer: ArrayBuffer | null = null;
    private slabs: Slab[] = [];
    private currentSlab = 0;
    private totalAllocated = 0;

    constructor(config: ArenaConfig = {}) {
        const sizeBytes = config.sizeBytes ?? DEFAULT_SIZE_BYTES;
        let slabSizeBytes = config.slabSizeBytes ?? DEFAULT_SLAB_SIZE_BYTES;

        if (sizeBytes <= 0) {
            throw new Error('Arena sizeBytes must be positive');
        }
        if (sizeBytes > MAX_ARENA_SIZE) {
            throw new Error(`Arena sizeBytes must not exceed ${MAX_ARENA_SIZE} (1GB)`);
        }
        if (slabSizeBytes < MIN_SLAB_SIZE || !isPowerOfTwo(slabSizeBytes)) {
            throw new Error(`Arena slabSizeBytes must be >= ${MIN_SLAB_SIZE} and a power of 2`);
        }
        if (slabSizeBytes > sizeBytes) {
            throw new Error('Arena slabSizeBytes must not exceed sizeBytes');
        }

        this.config = {
            sizeBytes,
            slabSizeBytes,
        };
    }

    /**
     * Initialize the arena with pre-allocated memory
     */
    async initialize(): Promise<void> {
        // In a real implementation, this would use mmap or similar
        // For TypeScript, we use ArrayBuffer
        this.buffer = new ArrayBuffer(this.config.sizeBytes);

        // Create slabs
        const numSlabs = Math.floor(this.config.sizeBytes / this.config.slabSizeBytes);
        for (let i = 0; i < numSlabs; i++) {
            const start = i * this.config.slabSizeBytes;
            const view = new Uint8Array(this.buffer, start, this.config.slabSizeBytes);
            this.slabs.push({ buffer: view, offset: 0 });
        }
    }

    /**
     * Allocate memory from the arena (zero-copy)
     * @param size Number of bytes to allocate
     * @returns Uint8Array view into arena memory
     */
    allocate(size: number): Uint8Array {
        if (!this.buffer) {
            throw new Error('Arena not initialized');
        }

        // Find a slab with enough space
        while (this.currentSlab < this.slabs.length) {
            const slab = this.slabs[this.currentSlab];
            const remaining = this.config.slabSizeBytes - slab.offset;

            if (remaining >= size) {
                const view = new Uint8Array(
                    slab.buffer.buffer,
                    slab.buffer.byteOffset + slab.offset,
                    size
                );
                slab.offset += size;
                this.totalAllocated += size;
                return view;
            }

            // Move to next slab
            this.currentSlab++;
        }

        throw new Error('Arena out of memory');
    }

    /**
     * Allocate and copy data into arena
     */
    allocateAndCopy(data: Uint8Array): Uint8Array {
        const view = this.allocate(data.length);
        view.set(data);
        return view;
    }

    /**
     * Get bytes currently used
     */
    getUsedBytes(): number {
        return this.totalAllocated;
    }

    /**
     * Get bytes remaining
     */
    getFreeBytes(): number {
        return this.config.sizeBytes - this.totalAllocated;
    }

    /**
     * Reset the arena (instant deallocation)
     */
    reset(): void {
        for (const slab of this.slabs) {
            slab.offset = 0;
        }
        this.currentSlab = 0;
        this.totalAllocated = 0;
    }

    /**
     * Get arena statistics
     */
    getStats(): {
        totalBytes: number;
        usedBytes: number;
        freeBytes: number;
        slabCount: number;
        currentSlab: number;
    } {
        return {
            totalBytes: this.config.sizeBytes,
            usedBytes: this.totalAllocated,
            freeBytes: this.getFreeBytes(),
            slabCount: this.slabs.length,
            currentSlab: this.currentSlab,
        };
    }
}
