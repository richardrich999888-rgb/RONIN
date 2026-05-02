/**
 * KAIRON Core - AVEG Kernel-Bypass Transport
 * io_uring-style async I/O for sub-microsecond latency
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

/** When set, transport will connect to aveg-daemon for real send/receive (not yet implemented). */
export interface DaemonEndpoint {
    host: string;
    port: number;
}

export interface TransportConfig {
    /** Maximum pending operations (default: 4096) */
    queueDepth?: number;
    /** Batch size for io_uring submissions (default: 32) */
    batchSize?: number;
    /** Enable zero-copy send (default: true) */
    zeroCopy?: boolean;
    /** Max payload size in bytes (default: 64KB) */
    maxPayloadBytes?: number;
    /** Daemon TCP endpoint; when set, send/receive use framed proto (see docs/AVEG_FOCUS.md). Not yet implemented. */
    daemonEndpoint?: DaemonEndpoint;
}

const MAX_TARGET_LENGTH = 256;
const DEFAULT_MAX_PAYLOAD_BYTES = 64 * 1024;

interface PendingOperation {
    target: string;
    data: Uint8Array;
    timestamp: bigint;
    resolve: () => void;
    reject: (error: Error) => void;
}

/**
 * AVEG Transport
 * Kernel-bypass network transport using io_uring-style operations
 * In production, this would use actual io_uring via native bindings
 */
export class AVEGTransport {
    private config: Required<TransportConfig>;
    private pendingOps: PendingOperation[] = [];
    private connections = new Map<string, { latencyNs: bigint }>();
    private lastLatencyNs: bigint = BigInt(0);
    private initialized = false;

    constructor(config: TransportConfig = {}) {
        this.config = {
            queueDepth: config.queueDepth ?? 4096,
            batchSize: config.batchSize ?? 32,
            zeroCopy: config.zeroCopy !== false,
            maxPayloadBytes: config.maxPayloadBytes ?? DEFAULT_MAX_PAYLOAD_BYTES,
        };
    }

    /**
     * Initialize the transport layer
     */
    async initialize(): Promise<void> {
        if (this.initialized) return;
        // In production: io_uring_setup()
        this.initialized = true;
    }

    /**
     * Send data to a target with zero-copy semantics.
     * Target must be non-empty and <= 256 chars; payload <= maxPayloadBytes.
     */
    async send(target: string, data: Uint8Array): Promise<void> {
        if (!this.initialized) {
            throw new Error('Transport not initialized');
        }
        if (!target || typeof target !== 'string' || target.length > MAX_TARGET_LENGTH) {
            throw new Error(`Transport: invalid target (non-empty, <= ${MAX_TARGET_LENGTH} chars)`);
        }
        if (data.length > this.config.maxPayloadBytes) {
            throw new Error(
                `Transport: payload size ${data.length} exceeds maxPayloadBytes ${this.config.maxPayloadBytes}`
            );
        }

        const startNs = process.hrtime.bigint();

        return new Promise((resolve, reject) => {
            const op: PendingOperation = {
                target,
                data,
                timestamp: startNs,
                resolve: () => {
                    this.lastLatencyNs = process.hrtime.bigint() - startNs;
                    this.updateConnectionStats(target, this.lastLatencyNs);
                    resolve();
                },
                reject,
            };

            this.pendingOps.push(op);

            // Simulate io_uring batch submission
            if (this.pendingOps.length >= this.config.batchSize) {
                this.flushBatch();
            } else {
                // Immediate flush for low-latency (in real io_uring: IORING_SETUP_SQPOLL)
                setImmediate(() => this.flushBatch());
            }
        });
    }

    /**
     * Flush pending operations (simulates io_uring_enter)
     */
    private flushBatch(): void {
        const batch = this.pendingOps.splice(0, this.config.batchSize);

        for (const op of batch) {
            // In production: submit to io_uring sqe
            // Simulated: immediate completion
            op.resolve();
        }
    }

    /**
     * Receive data (simulates io_uring recv).
     * When AVEG daemon is connected, this would read from the completion queue.
     * Returns null when no message is available within timeout ms.
     */
    async receive(timeout: number = 1000): Promise<{ source: string; data: Uint8Array } | null> {
        if (!this.initialized) {
            throw new Error('Transport not initialized');
        }
        // In production: io_uring_wait_cqe with timeout; daemon protocol
        return null;
    }

    /**
     * Get last measured latency in nanoseconds
     */
    getLatencyNs(): bigint {
        return this.lastLatencyNs;
    }

    /**
     * Get connection statistics
     */
    getConnectionStats(target: string): { latencyNs: bigint } | undefined {
        return this.connections.get(target);
    }

    /**
     * Update connection statistics
     */
    private updateConnectionStats(target: string, latencyNs: bigint): void {
        this.connections.set(target, { latencyNs });
    }

    /**
     * Shutdown the transport
     */
    async shutdown(): Promise<void> {
        // Flush remaining operations
        while (this.pendingOps.length > 0) {
            this.flushBatch();
        }
        this.connections.clear();
        this.initialized = false;
    }

    /**
     * Get transport statistics
     */
    getStats(): {
        queueDepth: number;
        pendingOps: number;
        activeConnections: number;
    } {
        return {
            queueDepth: this.config.queueDepth,
            pendingOps: this.pendingOps.length,
            activeConnections: this.connections.size,
        };
    }
}
