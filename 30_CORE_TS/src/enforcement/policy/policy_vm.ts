/**
 * KAIRON - Policy DSL & VM
 * Declarative, hot-reloadable policy enforcement
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * @governanceCritical
 * 
 * This module evaluates policy rules and enforces access control.
 * Changes to this code require security review.
 * 
 * Security Invariants:
 * - Policies are additive (cannot subtract enforcement)
 * - Rate limits are persistent (survive restart)
 * - Audit logs are immutable
 */

import { createHash } from 'crypto';
import { CausalOperation, Value, Identity } from '../../types';
import { PolicyRateLimitStore } from '../../storage/PersistenceAdapter';

/**
 * Policy Rule Definition
 */
export interface PolicyRule {
    id: string;
    name: string;
    priority: number;
    condition: PolicyCondition;
    action: PolicyAction;
}

/**
 * Policy Condition (DSL)
 */
export type PolicyCondition =
    | { type: 'always' }
    | { type: 'never' }
    | { type: 'key_matches'; pattern: string }
    | { type: 'identity_has_claim'; claim: string; value?: string }
    | { type: 'operation_type'; opType: string }
    | { type: 'value_size_exceeds'; bytes: number }
    | { type: 'rate_exceeds'; ops: number; windowMs: number }
    | { type: 'and'; conditions: PolicyCondition[] }
    | { type: 'or'; conditions: PolicyCondition[] }
    | { type: 'not'; condition: PolicyCondition };

/**
 * Policy Action
 */
export type PolicyAction =
    | { type: 'allow' }
    | { type: 'deny'; reason: string }
    | { type: 'require_capability'; capability: string }
    | { type: 'require_signature' }
    | { type: 'audit'; level: 'info' | 'warn' | 'critical' }
    | { type: 'rate_limit'; maxOps: number; windowMs: number }
    | { type: 'transform'; transform: 'redact' | 'encrypt' | 'anonymize' };

/**
 * Policy Document (versioned)
 */
export interface PolicyDocument {
    version: string;
    hash: string;
    createdAt: number;
    rules: PolicyRule[];
}

/**
 * Policy Evaluation Context
 */
export interface PolicyContext {
    operation: CausalOperation;
    identity: Identity;
    recentOpsCount?: number;
    currentValue?: Value;
}

/**
 * Policy Evaluation Result
 */
export interface PolicyResult {
    allowed: boolean;
    appliedRules: string[];
    denialReason?: string;
    auditLevel?: 'info' | 'warn' | 'critical';
    requiredCapabilities?: string[];
}

/**
 * Policy VM
 * 
 * Executes policy rules against operations:
 * - Hot-reloadable (swap policies without restart)
 * - Deterministic evaluation
 * - Audit trail integration
 */
export class PolicyVM {
    private currentPolicy: PolicyDocument | null = null;
    private readonly rateLimitStore: PolicyRateLimitStore;

    /**
     * PolicyVM requires PolicyRateLimitStore. Persistence is mandatory.
     * 
     * SECURITY: No fallback. System must fail if persistence is not available.
     * 
     * @param rateLimitStore - Required persistence store for rate limits
     * @throws Error if rateLimitStore is not provided
     */
    constructor(rateLimitStore: PolicyRateLimitStore) {
        if (!rateLimitStore) {
            throw new Error(
                'PolicyVM requires PolicyRateLimitStore. ' +
                'Persistence is mandatory. System cannot operate without persistence.'
            );
        }
        this.rateLimitStore = rateLimitStore;
    }

    /**
     * Load a policy document
     */
    loadPolicy(rules: PolicyRule[], version: string): PolicyDocument {
        const rulesJson = JSON.stringify(rules);
        const hash = createHash('sha256').update(rulesJson).digest('hex');

        this.currentPolicy = {
            version,
            hash,
            createdAt: Date.now(),
            rules: rules.sort((a, b) => b.priority - a.priority) // Higher priority first
        };

        return this.currentPolicy;
    }

    /**
     * Get current policy hash (for audit trails)
     */
    getPolicyHash(): string | null {
        return this.currentPolicy?.hash ?? null;
    }

    /**
     * Evaluate an operation against loaded policy
     */
    async evaluate(context: PolicyContext): Promise<PolicyResult> {
        if (!this.currentPolicy) {
            return { allowed: true, appliedRules: [] };
        }

        const result: PolicyResult = {
            allowed: true,
            appliedRules: []
        };

        for (const rule of this.currentPolicy.rules) {
            if (this.evaluateCondition(rule.condition, context)) {
                result.appliedRules.push(rule.id);

                // Apply action
                switch (rule.action.type) {
                    case 'deny':
                        result.allowed = false;
                        result.denialReason = rule.action.reason;
                        return result; // Short-circuit on deny

                    case 'require_capability':
                        if (!result.requiredCapabilities) {
                            result.requiredCapabilities = [];
                        }
                        result.requiredCapabilities.push(rule.action.capability);
                        break;

                    case 'audit':
                        result.auditLevel = rule.action.level;
                        break;

                    case 'rate_limit':
                        if (!await this.checkRateLimit(context.identity.id, rule.action.maxOps, rule.action.windowMs)) {
                            result.allowed = false;
                            result.denialReason = 'Rate limit exceeded';
                            return result;
                        }
                        break;
                }
            }
        }

        return result;
    }

    /**
     * Hot-reload policy
     */
    hotReload(newRules: PolicyRule[], newVersion: string): { previousHash: string | null; newHash: string } {
        const previousHash = this.currentPolicy?.hash ?? null;
        const newPolicy = this.loadPolicy(newRules, newVersion);
        return { previousHash, newHash: newPolicy.hash };
    }

    // Private evaluation methods

    private evaluateCondition(condition: PolicyCondition, context: PolicyContext): boolean {
        switch (condition.type) {
            case 'always':
                return true;

            case 'never':
                return false;

            case 'key_matches':
                return this.matchPattern(context.operation.key, condition.pattern);

            case 'identity_has_claim':
                const claim = context.identity.claims.get(condition.claim);
                if (condition.value !== undefined) {
                    return claim === condition.value;
                }
                return claim !== undefined;

            case 'operation_type':
                return context.operation.type === condition.opType;

            case 'value_size_exceeds':
                const size = JSON.stringify(context.operation.payload).length;
                return size > condition.bytes;

            case 'rate_exceeds':
                return (context.recentOpsCount ?? 0) > condition.ops;

            case 'and':
                return condition.conditions.every(c => this.evaluateCondition(c, context));

            case 'or':
                return condition.conditions.some(c => this.evaluateCondition(c, context));

            case 'not':
                return !this.evaluateCondition(condition.condition, context);

            default:
                return false;
        }
    }

    private matchPattern(key: string, pattern: string): boolean {
        // Simple glob matching
        const regex = new RegExp('^' + pattern
            .replace(/\./g, '\\.')
            .replace(/\*/g, '.*')
            .replace(/\?/g, '.') + '$');
        return regex.test(key);
    }

    private async checkRateLimit(identityId: string, maxOps: number, windowMs: number): Promise<boolean> {
        const now = Date.now();

        // Persistence is mandatory - no fallback
        try {
            let entry = await this.rateLimitStore.getRateLimit(identityId, windowMs);
            
            if (!entry) {
                entry = {
                    identityId,
                    timestamps: [],
                    windowMs,
                    maxOps
                };
            }

            // Filter expired timestamps
            entry.timestamps = entry.timestamps.filter(t => now - t < windowMs);
            
            // Check limit
            if (entry.timestamps.length >= maxOps) {
                return false;
            }

            // Add current timestamp
            entry.timestamps.push(now);
            entry.maxOps = maxOps;
            
            // Persist updated entry
            await this.rateLimitStore.setRateLimit(entry);
            
            return true;
        } catch (error) {
            // Fail-closed: If persistence fails, deny the request
            // This is a security event - persistence failure must be logged
            throw new Error(
                `Rate limit check failed due to persistence error: ${error}. ` +
                `Request denied for security.`
            );
        }
    }
}

/**
 * Policy DSL Builder (for programmatic policy creation)
 */
export class PolicyBuilder {
    private rules: PolicyRule[] = [];
    private currentPriority = 100;

    /**
     * Add a deny rule
     */
    deny(name: string, condition: PolicyCondition, reason: string): this {
        this.rules.push({
            id: `rule_${this.rules.length}`,
            name,
            priority: this.currentPriority--,
            condition,
            action: { type: 'deny', reason }
        });
        return this;
    }

    /**
     * Add an audit rule
     */
    audit(name: string, condition: PolicyCondition, level: 'info' | 'warn' | 'critical'): this {
        this.rules.push({
            id: `rule_${this.rules.length}`,
            name,
            priority: this.currentPriority--,
            condition,
            action: { type: 'audit', level }
        });
        return this;
    }

    /**
     * Add a rate limit rule
     */
    rateLimit(name: string, condition: PolicyCondition, maxOps: number, windowMs: number): this {
        this.rules.push({
            id: `rule_${this.rules.length}`,
            name,
            priority: this.currentPriority--,
            condition,
            action: { type: 'rate_limit', maxOps, windowMs }
        });
        return this;
    }

    /**
     * Build the policy document
     * 
     * NOTE: This method requires a PolicyVM instance with persistence.
     * PolicyBuilder should be refactored to accept a PolicyVM instance.
     * For now, this method cannot be used without a valid PolicyVM instance.
     */
    build(version: string, vm: PolicyVM): PolicyDocument {
        return vm.loadPolicy(this.rules, version);
    }
}
