/**
 * KAIRON - Rate Limiter
 * Sliding window rate limiter for request throttling
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface RateLimitConfig {
    requestsPerSecond: number;
    requestsPerMinute: number;
    requestsPerHour?: number;
    windowSize?: number; // seconds
}

export interface RateLimitResult {
    allowed: boolean;
    retryAfter?: number; // seconds until next allowed request
    remaining?: number; // remaining requests in current window
}

import { TimeProvider, SystemTimeProvider } from '../types';

export class RateLimiter {
    private requests: Map<string, number[]> = new Map();
    private config: Required<RateLimitConfig>;
    private cleanupInterval: NodeJS.Timeout | null = null;
    private timeProvider: TimeProvider;

    constructor(config: RateLimitConfig, timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.config = {
            requestsPerSecond: config.requestsPerSecond,
            requestsPerMinute: config.requestsPerMinute,
            requestsPerHour: config.requestsPerHour || 10000,
            windowSize: config.windowSize || 60
        };
        this.timeProvider = timeProvider;
    }

    private ensureStarted(): void {
        if (!this.cleanupInterval && typeof setInterval !== 'undefined') {
            // Cleanup old entries every minute
            this.cleanupInterval = setInterval(() => {
                this.cleanup();
            }, 60000);
        }
    }

    /**
     * Check if request is allowed
     */
    isAllowed(key: string): RateLimitResult {
        this.ensureStarted();
        const now = this.timeProvider.now() / 1000; // Convert to seconds

        if (!this.requests.has(key)) {
            this.requests.set(key, []);
        }

        const timestamps = this.requests.get(key)!;

        // Clean old entries (older than 1 hour)
        const oneHourAgo = now - 3600;
        const filtered = timestamps.filter(t => t > oneHourAgo);
        this.requests.set(key, filtered);

        // Check per-second limit
        const recent1s = filtered.filter(t => t > now - 1).length;
        if (recent1s >= this.config.requestsPerSecond) {
            const oldestInWindow = Math.min(...filtered.filter(t => t > now - 1));
            return {
                allowed: false,
                retryAfter: Math.ceil(1 - (now - oldestInWindow)),
                remaining: 0
            };
        }

        // Check per-minute limit
        const recent1m = filtered.filter(t => t > now - 60).length;
        if (recent1m >= this.config.requestsPerMinute) {
            const oldestInWindow = Math.min(...filtered.filter(t => t > now - 60));
            return {
                allowed: false,
                retryAfter: Math.ceil(60 - (now - oldestInWindow)),
                remaining: 0
            };
        }

        // Check per-hour limit
        if (filtered.length >= this.config.requestsPerHour) {
            const oldestInWindow = Math.min(...filtered);
            return {
                allowed: false,
                retryAfter: Math.ceil(3600 - (now - oldestInWindow)),
                remaining: 0
            };
        }

        // Record request
        filtered.push(now);
        this.requests.set(key, filtered);

        return {
            allowed: true,
            remaining: this.config.requestsPerMinute - recent1m - 1
        };
    }

    /**
     * Get retry after time for a key
     */
    getRetryAfter(key: string): number {
        const result = this.isAllowed(key);
        return result.retryAfter || 0;
    }

    /**
     * Reset rate limit for a key
     */
    reset(key: string): void {
        this.requests.delete(key);
    }

    /**
     * Cleanup old entries
     */
    private cleanup(): void {
        const now = this.timeProvider.now() / 1000;
        const oneHourAgo = now - 3600;

        for (const [key, timestamps] of this.requests.entries()) {
            const filtered = timestamps.filter(t => t > oneHourAgo);
            if (filtered.length === 0) {
                this.requests.delete(key);
            } else {
                this.requests.set(key, filtered);
            }
        }
    }

    /**
     * Destroy rate limiter and cleanup
     */
    destroy(): void {
        if (this.cleanupInterval) {
            clearInterval(this.cleanupInterval);
            this.cleanupInterval = null;
        }
        this.requests.clear();
    }
}




















