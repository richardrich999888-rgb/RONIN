/**
 * D-ChronoLattice - Policy Types & Engine (RFC 0004)
 * Defines temporal capabilities, principals, and the policy evaluation engine.
 */

// --- RFC 0004 Section 4: Capabilities ---
export enum TemporalCapability {
    TEMPORAL_READ = 'TEMPORAL_READ',
    TEMPORAL_REWIND = 'TEMPORAL_REWIND',
    TEMPORAL_BRANCH = 'TEMPORAL_BRANCH',
    TEMPORAL_MERGE = 'TEMPORAL_MERGE',
    TEMPORAL_EXPORT = 'TEMPORAL_EXPORT',
    TEMPORAL_IMPORT = 'TEMPORAL_IMPORT',
    TEMPORAL_OVERRIDE = 'TEMPORAL_OVERRIDE'
}

// --- RFC 0004 Section 5.1: Principal ---
export interface TemporalPrincipal {
    id: string;
    role: string;
    capabilities: Set<TemporalCapability>;
    publicKey?: string;
}

// --- RFC 0004 Section 6: Policy ---
export interface TemporalPolicy {
    allow: PolicyRule[];
    deny: PolicyRule[];
}

export interface PolicyRule {
    capability: TemporalCapability;
    scope?: {
        branch?: string;
        maxDepth?: number;
        objectPattern?: string;
    };
}

export class TemporalPolicyEngine {
    constructor(private policy: TemporalPolicy) { }

    /**
     * Evaluate if a principal can perform an action (RFC 0004 Section 6)
     */
    evaluate(principal: TemporalPrincipal, capability: TemporalCapability, context: any): boolean {
        // 1. Check if principal has the raw capability
        if (!principal.capabilities.has(capability)) {
            console.warn(`[Policy] DENIED: Principal ${principal.id} lacks capability ${capability}`);
            return false;
        }

        // 2. Evaluate Explicit Deny Rules (Overrides Allow)
        for (const rule of this.policy.deny) {
            if (rule.capability === capability && this.matchesScope(rule, context)) {
                console.warn(`[Policy] DENIED: Policy forbids ${capability} in this context`);
                return false;
            }
        }

        // 3. Evaluate Allow Rules
        // If allow list is empty, we default to "allow if capability exists" (per RFC typical, but can be strict)
        // For RFC 0004 "Least Temporal Authority", we can implement strict whitelist.
        // Here we assume if capability is present and not denied, it's allowed, unless specific constraints exist.

        return true;
    }

    private matchesScope(rule: PolicyRule, context: any): boolean {
        if (!rule.scope) return true;

        if (rule.scope.branch && context.branch !== rule.scope.branch) return false;
        if (rule.scope.objectPattern && context.path && !context.path.join('.').match(rule.scope.objectPattern)) return false;

        // Logic for maxDepth etc would go here
        return true;
    }
}
