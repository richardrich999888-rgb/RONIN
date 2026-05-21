/**
 * KAIRON Platform - Rate Limiter
 * Per-tenant and per-endpoint rate limiting
 */

export interface RateLimitConfig {
    requestsPerMinute: number;
    requestsPerHour: number;
    requestsPerDay: number;
    burstSize?: number;
}

export class RateLimiter {
    private config: RateLimitConfig;
    private counters: Map<string, {
        minute: { count: number; resetAt: number };
        hour: { count: number; resetAt: number };
        day: { count: number; resetAt: number };
    }> = new Map();

    constructor(config: RateLimitConfig) {
        this.config = config;
    }

    /**
     * Check if request is allowed
     */
    async checkLimit(identifier: string, endpoint: string): Promise<boolean> {
        const key = `${identifier}:${endpoint}`;
        const now = Date.now();

        let counter = this.counters.get(key);
        if (!counter) {
            counter = {
                minute: { count: 0, resetAt: now + 60 * 1000 },
                hour: { count: 0, resetAt: now + 60 * 60 * 1000 },
                day: { count: 0, resetAt: now + 24 * 60 * 60 * 1000 },
            };
            this.counters.set(key, counter);
        }

        // Reset counters if expired
        if (now >= counter.minute.resetAt) {
            counter.minute = { count: 0, resetAt: now + 60 * 1000 };
        }
        if (now >= counter.hour.resetAt) {
            counter.hour = { count: 0, resetAt: now + 60 * 60 * 1000 };
        }
        if (now >= counter.day.resetAt) {
            counter.day = { count: 0, resetAt: now + 24 * 60 * 60 * 1000 };
        }

        // Check limits
        if (counter.minute.count >= this.config.requestsPerMinute) {
            return false;
        }
        if (counter.hour.count >= this.config.requestsPerHour) {
            return false;
        }
        if (counter.day.count >= this.config.requestsPerDay) {
            return false;
        }

        // Increment counters
        counter.minute.count++;
        counter.hour.count++;
        counter.day.count++;

        return true;
    }

    /**
     * Get current rate limit status
     */
    getStatus(identifier: string, endpoint: string): {
        minute: { count: number; limit: number };
        hour: { count: number; limit: number };
        day: { count: number; limit: number };
    } {
        const key = `${identifier}:${endpoint}`;
        const counter = this.counters.get(key);

        if (!counter) {
            return {
                minute: { count: 0, limit: this.config.requestsPerMinute },
                hour: { count: 0, limit: this.config.requestsPerHour },
                day: { count: 0, limit: this.config.requestsPerDay },
            };
        }

        return {
            minute: { count: counter.minute.count, limit: this.config.requestsPerMinute },
            hour: { count: counter.hour.count, limit: this.config.requestsPerHour },
            day: { count: counter.day.count, limit: this.config.requestsPerDay },
        };
    }

    /**
     * Reset rate limit for identifier
     */
    reset(identifier: string, endpoint?: string): void {
        if (endpoint) {
            this.counters.delete(`${identifier}:${endpoint}`);
        } else {
            // Reset all endpoints for identifier
            for (const key of this.counters.keys()) {
                if (key.startsWith(`${identifier}:`)) {
                    this.counters.delete(key);
                }
            }
        }
    }
}





















