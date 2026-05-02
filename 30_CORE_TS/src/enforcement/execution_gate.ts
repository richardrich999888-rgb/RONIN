/**
 * KAIRON - Execution Gate
 * Final enforcement gate coordinating all guards
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { Capability } from '../types';
import { OperationGuard, OperationGuardConfig, OperationGuardResult } from './operation_guard';
import { IdentityGuard, IdentityGuardConfig } from './identity_guard';
import { CapabilityGuard, CapabilityGuardConfig } from './capability_guard';
import { RateLimitGuard, RateLimitGuardConfig, RateLimitGuardResult } from './rate_limit_guard';
import { ResourceGuard, ResourceLimits } from './resource_guard';
import { AuditLogger } from '../security/AuditLogger';
import { TimeProvider, SystemTimeProvider } from '../types';

// Re-export guard configs for external use
export type { RateLimitGuardConfig } from './rate_limit_guard';
export type { IdentityGuardConfig } from './identity_guard';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface EnforcementPolicy {
    requireSignatures: boolean;
    requireIdentityVerification: boolean;
    requireCapabilities: boolean;
    enableRateLimits: boolean;
    enableResourceLimits: boolean;
    resourceLimits: ResourceLimits;
    operationGuardConfig?: Partial<OperationGuardConfig>;
    identityGuardConfig?: Partial<IdentityGuardConfig>;
    capabilityGuardConfig?: Partial<CapabilityGuardConfig>;
    rateLimitGuardConfig?: RateLimitGuardConfig;
}

export interface EnforcementResult {
    authorized: boolean;
    reason?: string;
    guardResults: {
        operation?: OperationGuardResult;
        identity?: boolean;
        capability?: boolean;
        rateLimit?: RateLimitGuardResult;
        resource?: { allowed: boolean; reason?: string };
    };
    timestamp: number;
}

export interface EnforcementContext {
    identity: string;
    capability?: Capability;
}

// ═══════════════════════════════════════════════════════════════════════════════
// EXECUTION GATE
// ═══════════════════════════════════════════════════════════════════════════════

export class ExecutionGate {
    private policy: EnforcementPolicy;
    private operationGuard: OperationGuard | null = null;
    private identityGuard: IdentityGuard | null = null;
    private capabilityGuard: CapabilityGuard | null = null;
    private rateLimitGuard: RateLimitGuard | null = null;
    private resourceGuard: ResourceGuard | null = null;
    private auditLogger: AuditLogger;
    private timeProvider: TimeProvider;

    constructor(policy: EnforcementPolicy, auditLogger?: AuditLogger, timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.policy = policy;
        this.timeProvider = timeProvider;
        this.auditLogger = auditLogger || new AuditLogger([], true, this.timeProvider);
        this._initializeGuards();
    }

    /**
     * Authorize an operation before execution
     */
    async authorize(
        operation: CausalOperation,
        context: EnforcementContext
    ): Promise<EnforcementResult> {
        const guardResults: EnforcementResult['guardResults'] = {};
        const timestamp = this.timeProvider.now();

        // Pre-check: If policy requires capability, one must be provided.
        if (this.policy.requireCapabilities && !context.capability) {
            const reason = 'Capability required by policy but not provided in context.';
            const result: EnforcementResult = {
                authorized: false,
                reason,
                guardResults: { capability: false },
                timestamp
            };
            await this.auditLogger.logSecurityEvent('enforcement_denied', context.identity, { operation: operation.id, reason }, 'critical');
            return result;
        }

        try {
            // Run all enabled guards in parallel
            const checks = await this.runAllGuards(operation, context);

            guardResults.operation = checks.operation;
            guardResults.identity = checks.identity;
            guardResults.capability = checks.capability;
            guardResults.rateLimit = checks.rateLimit;
            guardResults.resource = checks.resource;

            // Check if any guard failed
            const failures = this.collectFailures(checks);
            if (failures.length > 0) {
                const result: EnforcementResult = {
                    authorized: false,
                    reason: `Enforcement failed: ${failures.join(', ')}`,
                    guardResults,
                    timestamp
                };

                // Log enforcement failure
                await this.auditLogger.logSecurityEvent(
                    'enforcement_denied',
                    context.identity,
                    {
                        operation: operation.id,
                        reason: result.reason,
                        guardResults
                    },
                    'warning'
                );

                return result;
            }

            // All guards passed
            const result: EnforcementResult = {
                authorized: true,
                guardResults,
                timestamp
            };

            // Log enforcement success
            await this.auditLogger.logSecurityEvent(
                'enforcement_allowed',
                context.identity,
                {
                    operation: operation.id,
                    guardResults
                },
                'info'
            );

            return result;
        } catch (error) {
            // Log enforcement error
            await this.auditLogger.logSecurityEvent(
                'enforcement_error',
                context.identity,
                {
                    operation: operation.id,
                    error: error instanceof Error ? error.message : String(error)
                },
                'error'
            );

            return {
                authorized: false,
                reason: `Enforcement error: ${error instanceof Error ? error.message : String(error)}`,
                guardResults,
                timestamp
            };
        }
    }

    /**
     * Run all enabled guards
     */
    private async runAllGuards(
        operation: CausalOperation,
        context: EnforcementContext
    ): Promise<{
        operation?: OperationGuardResult;
        identity?: boolean;
        capability?: boolean;
        rateLimit?: RateLimitGuardResult;
        resource?: { allowed: boolean; reason?: string };
    }> {
        const promises: Promise<any>[] = [];
        const results: any = {};

        // Operation guard
        if (this.operationGuard) {
            promises.push(
                this.operationGuard.verify(operation).then(result => {
                    results.operation = result;
                })
            );
        }

        // Identity guard
        if (this.identityGuard) {
            promises.push(
                this.identityGuard.verifyIdentity(context.identity, operation).then(result => {
                    results.identity = result;
                })
            );
        }

        // Capability guard
        if (this.capabilityGuard && context.capability) {
            promises.push(
                this.capabilityGuard.verifyCapability(context.capability, operation).then(result => {
                    results.capability = result;
                })
            );
        }

        // Rate limit guard
        if (this.rateLimitGuard) {
            promises.push(
                this.rateLimitGuard.checkRateLimit(context.identity, operation).then(result => {
                    results.rateLimit = result;
                })
            );
        }

        // Resource guard
        if (this.resourceGuard) {
            promises.push(
                this.resourceGuard.checkLimits(operation).then(result => {
                    results.resource = result;
                })
            );
        }

        // Wait for all guards to complete
        await Promise.all(promises);

        return results;
    }

    /**
     * Collect failures from guard results
     */
    private collectFailures(checks: any): string[] {
        const failures: string[] = [];

        if (checks.operation && !checks.operation.valid) {
            failures.push(`Operation: ${checks.operation.reason}`);
        }

        if (checks.identity === false) {
            failures.push('Identity verification failed');
        }

        if (checks.capability === false) {
            failures.push('Capability verification failed');
        }

        if (checks.rateLimit && !checks.rateLimit.allowed) {
            failures.push(`Rate limit: retry after ${checks.rateLimit.retryAfter}s (${checks.rateLimit.limitType})`);
        }

        if (checks.resource && !checks.resource.allowed) {
            failures.push(`Resource limit: ${checks.resource.reason}`);
        }

        return failures;
    }

    /**
     * Update policy and re-initialize guards.
     */
    updatePolicy(newPolicy: Partial<EnforcementPolicy>): void {
        this.policy = { ...this.policy, ...newPolicy };
        this._initializeGuards();
    }

    /** 
     * Initializes or re-initializes guards based on the current policy.
     */
    private _initializeGuards(): void {
        this.operationGuard = new OperationGuard({
            ...this.policy.operationGuardConfig,
            requireSignatures: this.policy.requireSignatures
        });

        this.identityGuard = this.policy.requireIdentityVerification
            ? new IdentityGuard(this.policy.identityGuardConfig, this.timeProvider)
            : null;

        this.capabilityGuard = this.policy.requireCapabilities
            ? new CapabilityGuard(this.policy.capabilityGuardConfig)
            : null;

        this.rateLimitGuard = this.policy.enableRateLimits && this.policy.rateLimitGuardConfig
            ? new RateLimitGuard(this.policy.rateLimitGuardConfig)
            : null;

        this.resourceGuard = this.policy.enableResourceLimits
            ? new ResourceGuard(this.policy.resourceLimits)
            : null;
    }


    /**
     * Get policy
     */
    getPolicy(): EnforcementPolicy {
        return { ...this.policy };
    }

    /**
     * Get statistics from all guards
     */
    getStats(): {
        operationGuard?: any;
        identityGuard?: any;
        capabilityGuard?: any;
        rateLimitGuard?: any;
        resourceGuard?: any;
    } {
        return {
            operationGuard: this.operationGuard?.getStats(),
            identityGuard: this.identityGuard?.getStats(),
            capabilityGuard: this.capabilityGuard?.getStats(),
            rateLimitGuard: this.rateLimitGuard?.getStats(),
            resourceGuard: this.resourceGuard?.getStats()
        };
    }

    /**
     * Get audit log
     */
    getAuditLog(): any[] {
        return this.auditLogger.getLogs();
    }
}
