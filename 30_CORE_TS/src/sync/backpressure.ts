/**
 * KAIRON - Backpressure Controller
 * Network failure handling and bandwidth control
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface BackpressureConfig {
    maxQueueSize: number;
    lowWaterMark: number;      // Resume threshold
    highWaterMark: number;     // Pause threshold
    maxRetries: number;
    baseBackoffMs: number;
    maxBackoffMs: number;
    bandwidthLimit?: number;   // bytes per second
}

export interface BackpressureMetrics {
    queueSize: number;
    isPaused: boolean;
    retryCount: number;
    droppedMessages: number;
    averageLatency: number;
    bandwidth: number;         // current bandwidth usage
}

// ═══════════════════════════════════════════════════════════════════════════════
// BACKPRESSURE CONTROLLER
// ═══════════════════════════════════════════════════════════════════════════════

export class BackpressureController {
    private config: Required<BackpressureConfig>;
    private queue: Array<{ data: any; timestamp: number; size: number }> = [];
    private isPaused: boolean = false;
    private retryCount: number = 0;
    private droppedMessages: number = 0;
    private latencies: number[] = [];
    private bandwidthUsage: number = 0;
    private lastBandwidthReset: number = Date.now();
    private callbacks: {
        onPause?: () => void;
        onResume?: () => void;
        onDrop?: (data: any) => void;
    } = {};

    constructor(config: Partial<BackpressureConfig> = {}) {
        this.config = {
            maxQueueSize: config.maxQueueSize ?? 10000,
            lowWaterMark: config.lowWaterMark ?? 0.3,
            highWaterMark: config.highWaterMark ?? 0.8,
            maxRetries: config.maxRetries ?? 5,
            baseBackoffMs: config.baseBackoffMs ?? 100,
            maxBackoffMs: config.maxBackoffMs ?? 30000,
            bandwidthLimit: config.bandwidthLimit ?? 0 // 0 = no limit
        };
    }

    /**
     * Check if can accept more data
     */
    async checkCapacity(): Promise<boolean> {
        const queueRatio = this.queue.length / this.config.maxQueueSize;

        // Check queue size
        if (queueRatio >= this.config.highWaterMark) {
            if (!this.isPaused) {
                await this.applyBackpressure();
            }
            return false;
        }

        // Check bandwidth limit
        if (this.config.bandwidthLimit > 0) {
            const now = Date.now();
            const elapsedSeconds = (now - this.lastBandwidthReset) / 1000;

            if (elapsedSeconds >= 1) {
                // Reset bandwidth counter every second
                this.bandwidthUsage = 0;
                this.lastBandwidthReset = now;
            }

            if (this.bandwidthUsage >= this.config.bandwidthLimit) {
                return false;
            }
        }

        return true;
    }

    /**
     * Apply backpressure (pause processing)
     */
    async applyBackpressure(): Promise<void> {
        this.isPaused = true;

        if (this.callbacks.onPause) {
            this.callbacks.onPause();
        }

        // Wait for queue to drain below low water mark
        await this.waitForDrain();
    }

    /**
     * Wait for queue to drain
     */
    private async waitForDrain(): Promise<void> {
        return new Promise((resolve) => {
            const checkInterval = setInterval(() => {
                const queueRatio = this.queue.length / this.config.maxQueueSize;

                if (queueRatio <= this.config.lowWaterMark) {
                    this.isPaused = false;
                    clearInterval(checkInterval);

                    if (this.callbacks.onResume) {
                        this.callbacks.onResume();
                    }

                    resolve();
                }
            }, 100);
        });
    }

    /**
     * Throttle sync rate based on queue size
     */
    async throttleSyncRate(currentQueueSize: number): Promise<number> {
        const queueRatio = currentQueueSize / this.config.maxQueueSize;

        if (queueRatio < 0.5) {
            // Queue is healthy, full speed
            return 0;
        } else if (queueRatio < 0.7) {
            // Slow down slightly
            return 100;
        } else if (queueRatio < 0.9) {
            // Slow down more
            return 500;
        } else {
            // Critical, slow down significantly
            return 2000;
        }
    }

    /**
     * Enqueue data with backpressure
     */
    async enqueue(data: any, size: number): Promise<boolean> {
        // Check capacity
        const hasCapacity = await this.checkCapacity();
        if (!hasCapacity) {
            // Drop message if queue full
            this.droppedMessages++;
            if (this.callbacks.onDrop) {
                this.callbacks.onDrop(data);
            }
            return false;
        }

        // Add to queue
        this.queue.push({
            data,
            timestamp: Date.now(),
            size
        });

        // Update bandwidth usage
        this.bandwidthUsage += size;

        return true;
    }

    /**
     * Dequeue data
     */
    dequeue(): any | null {
        const item = this.queue.shift();
        if (!item) {
            return null;
        }

        // Track latency
        const latency = Date.now() - item.timestamp;
        this.latencies.push(latency);

        // Keep only last 100 latencies
        if (this.latencies.length > 100) {
            this.latencies.shift();
        }

        return item.data;
    }

    /**
     * Exponential backoff for retries
     */
    getBackoffDelay(attemptNumber: number): number {
        const delay = this.config.baseBackoffMs * Math.pow(2, attemptNumber);
        return Math.min(delay, this.config.maxBackoffMs);
    }

    /**
     * Retry with exponential backoff
     */
    async retryWithBackoff<T>(
        fn: () => Promise<T>,
        maxRetries?: number
    ): Promise<T> {
        const retries = maxRetries ?? this.config.maxRetries;
        let lastError: Error | null = null;

        for (let attempt = 0; attempt < retries; attempt++) {
            try {
                const result = await fn();
                this.retryCount = 0; // Reset on success
                return result;
            } catch (error) {
                lastError = error instanceof Error ? error : new Error(String(error));
                this.retryCount++;

                if (attempt < retries - 1) {
                    const delay = this.getBackoffDelay(attempt);
                    await new Promise(resolve => setTimeout(resolve, delay));
                }
            }
        }

        throw lastError || new Error('Max retries exceeded');
    }

    /**
     * Clear queue
     */
    clearQueue(): void {
        this.queue = [];
        this.isPaused = false;
    }

    /**
     * Get current metrics
     */
    getMetrics(): BackpressureMetrics {
        const averageLatency = this.latencies.length > 0
            ? this.latencies.reduce((a, b) => a + b, 0) / this.latencies.length
            : 0;

        return {
            queueSize: this.queue.length,
            isPaused: this.isPaused,
            retryCount: this.retryCount,
            droppedMessages: this.droppedMessages,
            averageLatency,
            bandwidth: this.bandwidthUsage
        };
    }

    /**
     * Set callbacks
     */
    setCallbacks(callbacks: {
        onPause?: () => void;
        onResume?: () => void;
        onDrop?: (data: any) => void;
    }): void {
        this.callbacks = callbacks;
    }

    /**
     * Get statistics
     */
    getStats(): {
        maxQueueSize: number;
        highWaterMark: number;
        lowWaterMark: number;
        bandwidthLimit: number;
    } {
        return {
            maxQueueSize: this.config.maxQueueSize,
            highWaterMark: this.config.highWaterMark,
            lowWaterMark: this.config.lowWaterMark,
            bandwidthLimit: this.config.bandwidthLimit
        };
    }
}
