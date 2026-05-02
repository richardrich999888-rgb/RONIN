/**
 * KAIRON - Rate Limit Guard
 * Pre-execution rate limiting enforcement
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { RateLimiter, RateLimitConfig } from '../security/RateLimiter';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface RateLimitGuardConfig {
    globalLimit: RateLimitConfig;
    perIdentityLimit?: RateLimitConfig;
    perOperationTypeLimits?: Map<string, RateLimitConfig>;
}

export interface RateLimitGuardResult {
    allowed: boolean;
    retryAfter?: number;
    remaining?: number;
    limitType?: 'global' | 'identity' | 'operation_type';
}

// ═══════════════════════════════════════════════════════════════════════════════
// RATE LIMIT GUARD
// ═══════════════════════════════════════════════════════════════════════════════

export class RateLimitGuard {
    private globalLimiter: RateLimiter;
    private identityLimiter: RateLimiter | null = null;
    private operationTypeLimiters: Map<string, RateLimiter> = new Map();

    constructor(config: RateLimitGuardConfig) {
        // Global rate limiter
        this.globalLimiter = new RateLimiter(config.globalLimit);

        // Per-identity rate limiter
        if (config.perIdentityLimit) {
            this.identityLimiter = new RateLimiter(config.perIdentityLimit);
        }

        // Per-operation-type rate limiters
        if (config.perOperationTypeLimits) {
            for (const [opType, limit] of config.perOperationTypeLimits.entries()) {
                this.operationTypeLimiters.set(opType, new RateLimiter(limit));
            }
        }
    }

    /**
     * Check rate limit before operation execution
     */
    async checkRateLimit(identity: string, operation: CausalOperation): Promise<RateLimitGuardResult> {
        // 1. Check global rate limit
        const globalResult = this.globalLimiter.isAllowed('global');
        if (!globalResult.allowed) {
            return {
                allowed: false,
                retryAfter: globalResult.retryAfter,
                remaining: 0,
                limitType: 'global'
            };
        }

        // 2. Check per-identity rate limit
        if (this.identityLimiter) {
            const identityResult = this.identityLimiter.isAllowed(identity);
            if (!identityResult.allowed) {
                return {
                    allowed: false,
                    retryAfter: identityResult.retryAfter,
                    remaining: 0,
                    limitType: 'identity'
                };
            }
        }

        // 3. Check per-operation-type rate limit
        const opTypeLimiter = this.operationTypeLimiters.get(operation.type);
        if (opTypeLimiter) {
            const opTypeResult = opTypeLimiter.isAllowed(`${identity}:${operation.type}`);
            if (!opTypeResult.allowed) {
                return {
                    allowed: false,
                    retryAfter: opTypeResult.retryAfter,
                    remaining: 0,
                    limitType: 'operation_type'
                };
            }
        }

        // All rate limits passed
        return {
            allowed: true,
            remaining: globalResult.remaining
        };
    }

    /**
     * Record operation (for post-execution accounting)
     */
    async recordOperation(identity: string, operation: CausalOperation): Promise<void> {
        // Rate limiters automatically record when isAllowed() is called
        // This method is for explicit recording if needed
    }

    /**
     * Get retry after time for an identity
     */
    getRetryAfter(identity: string): number {
        if (this.identityLimiter) {
            return this.identityLimiter.getRetryAfter(identity);
        }
        return 0;
    }

    /**
     * Reset rate limit for an identity
     */
    resetIdentityLimit(identity: string): void {
        if (this.identityLimiter) {
            this.identityLimiter.reset(identity);
        }

        // Also reset operation type limits for this identity
        for (const [opType, limiter] of this.operationTypeLimiters.entries()) {
            limiter.reset(`${identity}:${opType}`);
        }
    }

    /**
     * Reset global rate limit
     */
    resetGlobalLimit(): void {
        this.globalLimiter.reset('global');
    }

    /**
     * Destroy all rate limiters
     */
    destroy(): void {
        this.globalLimiter.destroy();
        if (this.identityLimiter) {
            this.identityLimiter.destroy();
        }
        for (const limiter of this.operationTypeLimiters.values()) {
            limiter.destroy();
        }
    }

    /**
     * Get statistics
     */
    getStats(): {
        globalLimiter: boolean;
        identityLimiter: boolean;
        operationTypeLimiters: number;
    } {
        return {
            globalLimiter: true,
            identityLimiter: this.identityLimiter !== null,
            operationTypeLimiters: this.operationTypeLimiters.size
        };
    }
}
