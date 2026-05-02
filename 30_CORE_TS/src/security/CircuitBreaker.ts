/**
 * KAIRON - Circuit Breaker Pattern
 * Prevents cascading failures and protects against overload
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export enum CircuitState {
    CLOSED = 'closed',     // Normal operation
    OPEN = 'open',         // Failing, reject requests
    HALF_OPEN = 'half_open' // Testing if service recovered
}

export interface CircuitBreakerConfig {
    failureThreshold: number;      // Failures before opening
    successThreshold: number;      // Successes before closing
    timeout: number;                // Time before attempting half-open (ms)
    monitoringWindow: number;       // Time window for failure counting (ms)
    halfOpenMaxCalls: number;       // Max calls in half-open state
}

export interface CircuitBreakerStats {
    state: CircuitState;
    failures: number;
    successes: number;
    lastFailureTime: number | null;
    totalCalls: number;
    totalFailures: number;
    totalSuccesses: number;
}

export class CircuitBreaker {
    private config: Required<CircuitBreakerConfig>;
    private state: CircuitState = CircuitState.CLOSED;
    private failures: number = 0;
    private successes: number = 0;
    private lastFailureTime: number | null = null;
    private totalCalls: number = 0;
    private totalFailures: number = 0;
    private totalSuccesses: number = 0;
    private failureHistory: number[] = [];

    constructor(config: Partial<CircuitBreakerConfig> = {}) {
        this.config = {
            failureThreshold: config.failureThreshold || 5,
            successThreshold: config.successThreshold || 2,
            timeout: config.timeout || 60000, // 1 minute
            monitoringWindow: config.monitoringWindow || 60000, // 1 minute
            halfOpenMaxCalls: config.halfOpenMaxCalls || 3,
            ...config
        };
    }

    /**
     * Execute function with circuit breaker protection
     */
    async execute<T>(fn: () => Promise<T>): Promise<T> {
        this.totalCalls++;

        // Check if circuit should transition
        this.updateState();

        // Reject if circuit is open
        if (this.state === CircuitState.OPEN) {
            throw new CircuitBreakerOpenError('Circuit breaker is OPEN');
        }

        // Limit calls in half-open state
        if (this.state === CircuitState.HALF_OPEN && this.successes >= this.config.halfOpenMaxCalls) {
            throw new CircuitBreakerOpenError('Circuit breaker HALF_OPEN limit reached');
        }

        try {
            const result = await fn();
            this.onSuccess();
            return result;
        } catch (error) {
            this.onFailure();
            throw error;
        }
    }

    /**
     * Check if circuit breaker allows execution
     */
    canExecute(): boolean {
        this.updateState();
        return this.state !== CircuitState.OPEN;
    }

    /**
     * Get current statistics
     */
    getStats(): CircuitBreakerStats {
        return {
            state: this.state,
            failures: this.failures,
            successes: this.successes,
            lastFailureTime: this.lastFailureTime,
            totalCalls: this.totalCalls,
            totalFailures: this.totalFailures,
            totalSuccesses: this.totalSuccesses
        };
    }

    /**
     * Reset circuit breaker
     */
    reset(): void {
        this.state = CircuitState.CLOSED;
        this.failures = 0;
        this.successes = 0;
        this.lastFailureTime = null;
        this.failureHistory = [];
    }

    /**
     * Update circuit breaker state
     */
    private updateState(): void {
        const now = Date.now();

        // Clean old failures from history
        this.failureHistory = this.failureHistory.filter(
            time => now - time < this.config.monitoringWindow
        );

        // Count failures in window
        this.failures = this.failureHistory.length;

        switch (this.state) {
            case CircuitState.CLOSED:
                // Open if failure threshold exceeded
                if (this.failures >= this.config.failureThreshold) {
                    this.state = CircuitState.OPEN;
                    this.lastFailureTime = now;
                }
                break;

            case CircuitState.OPEN:
                // Transition to half-open after timeout
                if (this.lastFailureTime && (now - this.lastFailureTime) >= this.config.timeout) {
                    this.state = CircuitState.HALF_OPEN;
                    this.successes = 0;
                }
                break;

            case CircuitState.HALF_OPEN:
                // Close if success threshold reached
                if (this.successes >= this.config.successThreshold) {
                    this.state = CircuitState.CLOSED;
                    this.failures = 0;
                    this.successes = 0;
                }
                // Re-open if failure occurs
                else if (this.failures > 0) {
                    this.state = CircuitState.OPEN;
                    this.lastFailureTime = now;
                }
                break;
        }
    }

    /**
     * Handle successful execution
     */
    private onSuccess(): void {
        this.totalSuccesses++;
        
        if (this.state === CircuitState.HALF_OPEN) {
            this.successes++;
        } else if (this.state === CircuitState.CLOSED) {
            // Reset failure count on success
            this.failures = 0;
            this.failureHistory = [];
        }
    }

    /**
     * Handle failed execution
     */
    private onFailure(): void {
        this.totalFailures++;
        const now = Date.now();
        
        this.failureHistory.push(now);
        this.lastFailureTime = now;
        this.failures = this.failureHistory.length;

        if (this.state === CircuitState.HALF_OPEN) {
            // Re-open immediately on failure in half-open
            this.state = CircuitState.OPEN;
            this.successes = 0;
        }
    }
}

export class CircuitBreakerOpenError extends Error {
    constructor(message: string) {
        super(message);
        this.name = 'CircuitBreakerOpenError';
    }
}

/**
 * Circuit breaker manager for multiple services
 */
export class CircuitBreakerManager {
    private breakers: Map<string, CircuitBreaker> = new Map();

    /**
     * Get or create circuit breaker for service
     */
    getBreaker(serviceName: string, config?: Partial<CircuitBreakerConfig>): CircuitBreaker {
        if (!this.breakers.has(serviceName)) {
            this.breakers.set(serviceName, new CircuitBreaker(config));
        }
        return this.breakers.get(serviceName)!;
    }

    /**
     * Get all circuit breaker stats
     */
    getAllStats(): Record<string, CircuitBreakerStats> {
        const stats: Record<string, CircuitBreakerStats> = {};
        for (const [name, breaker] of this.breakers.entries()) {
            stats[name] = breaker.getStats();
        }
        return stats;
    }

    /**
     * Reset all circuit breakers
     */
    resetAll(): void {
        for (const breaker of this.breakers.values()) {
            breaker.reset();
        }
    }
}




















