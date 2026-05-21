/**
 * KAIRON Core - AVEG Hardware-Accelerated HLC
 * High-precision Hybrid Logical Clock with hardware timestamps
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface HLCConfig {
    /** Maximum clock drift tolerance in milliseconds (default: 1000) */
    maxDriftMs?: number;
    /** Use high-resolution timer (default: true) */
    useHRTime?: boolean;
}

export interface AVEGTimestamp {
    wallTime: bigint;  // nanoseconds since epoch
    logical: number;
    nodeId: string;
}

/**
 * AVEG HLC
 * Hardware-accelerated Hybrid Logical Clock
 * Uses high-resolution timers for sub-microsecond precision
 */
export class AVEGHLC {
    private config: Required<HLCConfig>;
    private lastTimestamp: AVEGTimestamp | null = null;
    private driftNs: bigint = BigInt(0);
    private initialized = false;

    // Epoch offset for consistent timestamps
    private epochOffsetNs: bigint = BigInt(0);

    constructor(config: HLCConfig = {}) {
        this.config = {
            maxDriftMs: config.maxDriftMs ?? 1000,
            useHRTime: config.useHRTime !== false,
        };
    }

    /**
     * Initialize the HLC
     */
    async initialize(): Promise<void> {
        if (this.initialized) return;

        // Calculate epoch offset using high-resolution timer
        const nowMs = Date.now();
        const hrNs = process.hrtime.bigint();
        this.epochOffsetNs = BigInt(nowMs) * BigInt(1_000_000) - hrNs;

        this.initialized = true;
    }

    /**
     * Generate a new HLC timestamp
     */
    now(nodeId: string): AVEGTimestamp {
        const physicalNs = this.getPhysicalTimeNs();

        if (this.lastTimestamp === null) {
            this.lastTimestamp = {
                wallTime: physicalNs,
                logical: 0,
                nodeId,
            };
            return { ...this.lastTimestamp };
        }

        if (physicalNs > this.lastTimestamp.wallTime) {
            // Physical time advanced
            this.lastTimestamp = {
                wallTime: physicalNs,
                logical: 0,
                nodeId,
            };
        } else {
            // Same or regressed physical time - increment logical
            this.lastTimestamp = {
                wallTime: this.lastTimestamp.wallTime,
                logical: this.lastTimestamp.logical + 1,
                nodeId,
            };
        }

        return { ...this.lastTimestamp };
    }

    /**
     * Merge with a remote HLC timestamp
     */
    receive(remote: AVEGTimestamp, localNodeId: string): AVEGTimestamp {
        const physicalNs = this.getPhysicalTimeNs();
        const last = this.lastTimestamp || { wallTime: BigInt(0), logical: 0, nodeId: localNodeId };

        // Track drift
        if (remote.wallTime > physicalNs) {
            const drift = remote.wallTime - physicalNs;
            if (drift > this.driftNs) {
                this.driftNs = drift;
            }
        }

        // HLC merge algorithm
        let wallTime: bigint;
        let logical: number;

        if (physicalNs > last.wallTime && physicalNs > remote.wallTime) {
            wallTime = physicalNs;
            logical = 0;
        } else if (last.wallTime > remote.wallTime) {
            wallTime = last.wallTime;
            logical = last.logical + 1;
        } else if (remote.wallTime > last.wallTime) {
            wallTime = remote.wallTime;
            logical = remote.logical + 1;
        } else {
            // Equal wall times
            wallTime = last.wallTime;
            logical = Math.max(last.logical, remote.logical) + 1;
        }

        this.lastTimestamp = { wallTime, logical, nodeId: localNodeId };
        return { ...this.lastTimestamp };
    }

    /**
     * Compare two HLC timestamps
     */
    compare(a: AVEGTimestamp, b: AVEGTimestamp): number {
        if (a.wallTime < b.wallTime) return -1;
        if (a.wallTime > b.wallTime) return 1;
        if (a.logical < b.logical) return -1;
        if (a.logical > b.logical) return 1;
        return a.nodeId.localeCompare(b.nodeId);
    }

    /**
     * Get current drift from physical time
     */
    getDriftNs(): bigint {
        return this.driftNs;
    }

    /**
     * Get physical time in nanoseconds
     */
    private getPhysicalTimeNs(): bigint {
        if (this.config.useHRTime) {
            return process.hrtime.bigint() + this.epochOffsetNs;
        }
        return BigInt(Date.now()) * BigInt(1_000_000);
    }

    /**
     * Convert timestamp to string for debugging
     */
    toString(ts: AVEGTimestamp): string {
        return `${ts.wallTime}:${ts.logical}:${ts.nodeId}`;
    }

    /**
     * Parse timestamp from string
     */
    fromString(s: string): AVEGTimestamp {
        const [wallTime, logical, nodeId] = s.split(':');
        return {
            wallTime: BigInt(wallTime),
            logical: parseInt(logical, 10),
            nodeId,
        };
    }
}
