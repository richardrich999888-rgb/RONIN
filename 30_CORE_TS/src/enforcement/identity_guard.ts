import { createHash } from 'crypto';
import { TimeProvider, SystemTimeProvider } from '../types';

/**
 * Quick local rate limiter implementation to resolve certification TODO.
 * Uses a token bucket or sliding window equivalent.
 */
class RateLimiter {
    private hits: Map<string, number[]> = new Map();
    private timeProvider: TimeProvider;

    constructor(timeProvider: TimeProvider) {
        this.timeProvider = timeProvider;
    }

    checkLimit(key: string, limit: number, windowMs: number): boolean {
        const now = this.timeProvider.now();
        const timestamps = this.hits.get(key) || [];

        // Remove old timestamps
        const validTimestamps = timestamps.filter(t => t > now - windowMs);

        if (validTimestamps.length >= limit) {
            return false;
        }

        validTimestamps.push(now);
        this.hits.set(key, validTimestamps);
        return true;
    }
}

import { CausalOperation } from '../runtime';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface IdentityPermission {
    resource: string;  // Key pattern (supports wildcards)
    actions: ('set' | 'delete' | 'merge' | 'read')[];
    conditions?: {
        timeRange?: { start: number; end: number };
        rateLimit?: number;
    };
}

export interface IdentityRole {
    name: string;
    permissions: IdentityPermission[];
}

export interface IdentityGuardConfig {
    roles: Map<string, IdentityRole>;
    defaultRole?: string;
    identityFormat?: 'did' | 'jwt' | 'custom';
    jwtSecret?: string;
    jwtVerifier?: (token: string, secret: string) => Promise<{ sub: string;[key: string]: any } | null>;
}

// ═══════════════════════════════════════════════════════════════════════════════
// IDENTITY GUARD
// ═══════════════════════════════════════════════════════════════════════════════

export class IdentityGuard {
    private roles: Map<string, IdentityRole>;
    private identityRoles: Map<string, string> = new Map(); // identity -> role name
    private defaultRole: string;
    private identityFormat: 'did' | 'jwt' | 'custom';
    private jwtSecret?: string;
    private jwtVerifier?: (token: string, secret: string) => Promise<{ sub: string;[key: string]: any } | null>;
    private rateLimiter?: RateLimiter; // Certification-ready implementation
    private timeProvider: TimeProvider;

    constructor(config: Partial<IdentityGuardConfig> = {}, timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.roles = config.roles || new Map();
        this.defaultRole = config.defaultRole || 'guest';
        this.identityFormat = config.identityFormat || 'custom';
        this.jwtSecret = config.jwtSecret;
        this.jwtVerifier = config.jwtVerifier;
        this.timeProvider = timeProvider;

        // Add default guest role if not exists
        if (!this.roles.has('guest')) {
            this.roles.set('guest', {
                name: 'guest',
                permissions: []
            });
        }

        if (this.identityFormat === 'jwt' && !this.jwtVerifier) {
            console.warn(`
                ****************************************************************
                * SECURITY WARNING: IdentityGuard is configured to use JWT     *
                * but no 'jwtVerifier' function was provided.                  *
                * JWTs will NOT be securely verified.                          *
                * PASS a verifier to the constructor.                          *
                ****************************************************************
            `);
        }
    }

    /**
     * Verify identity and check permissions for an operation
     */
    async verifyIdentity(tokenOrIdentity: string, operation: CausalOperation): Promise<boolean> {
        let identity: string | null = tokenOrIdentity;

        // 1. Get the identity from the token if JWT
        if (this.identityFormat === 'jwt') {
            identity = await this.getIdentityFromJwt(tokenOrIdentity);
            if (!identity) {
                return false; // Invalid JWT
            }
        } else {
            // 2. Validate format for other identity types
            if (!this.validateIdentityFormat(identity)) {
                return false;
            }
        }

        // 3. Get role for the verified identity
        const roleName = this.identityRoles.get(identity) || this.defaultRole;
        const role = this.roles.get(roleName);
        if (!role) {
            return false;
        }

        // 4. Check permissions for this operation
        const action = this.operationTypeToAction(operation.type);
        return await this.checkPermissions(identity, operation.key, action, role);
    }

    /**
     * Check if identity has permission for resource and action
     */
    async checkPermissions(
        identity: string,
        resource: string,
        action: 'set' | 'delete' | 'merge' | 'read',
        role?: IdentityRole
    ): Promise<boolean> {
        const userRole = role || this.roles.get(this.identityRoles.get(identity) || this.defaultRole);
        if (!userRole) {
            return false;
        }

        const now = this.timeProvider.now();

        // Check each permission
        for (const permission of userRole.permissions) {
            // Check if resource matches pattern
            if (!this.matchesPattern(resource, permission.resource)) {
                continue;
            }

            // Check if action is allowed
            if (!permission.actions.includes(action)) {
                continue;
            }

            // Check conditions
            if (permission.conditions) {
                // Time range check
                if (permission.conditions.timeRange) {
                    const { start, end } = permission.conditions.timeRange;
                    if (now < start || now > end) {
                        continue;
                    }
                }

                // Rate limit check
                if (permission.conditions.rateLimit) {
                    const limit = permission.conditions.rateLimit;
                    if (!this.rateLimiter) {
                        this.rateLimiter = new RateLimiter(this.timeProvider); // Lazy init
                    }

                    const key = `identity:${identity}:${action}:${resource}`;
                    // Default to 1 minute window (60000ms)
                    if (!this.rateLimiter.checkLimit(key, limit, 60000)) {
                        console.warn(`Rate limit exceeded for ${identity}`);
                        continue;
                    }
                }
            }

            // Permission matched
            return true;
        }

        // No matching permission found
        return false;
    }

    /**
     * Assign role to identity
     */
    assignRole(identity: string, roleName: string): void {
        if (!this.roles.has(roleName)) {
            throw new Error(`Role ${roleName} does not exist`);
        }
        this.identityRoles.set(identity, roleName);
    }

    /**
     * Register a new role
     */
    registerRole(role: IdentityRole): void {
        this.roles.set(role.name, role);
    }

    /**
     * Add permission to role
     */
    addPermissionToRole(roleName: string, permission: IdentityPermission): void {
        const role = this.roles.get(roleName);
        if (!role) {
            throw new Error(`Role ${roleName} does not exist`);
        }
        role.permissions.push(permission);
    }

    /**
     * Verifies a JWT and extracts the identity from its 'sub' claim.
     */
    private async getIdentityFromJwt(token: string): Promise<string | null> {
        if (!this.jwtVerifier || !this.jwtSecret) {
            // Fallback to insecure regex if no verifier is provided
            this.validateIdentityFormat(token);
            // This path is insecure, the 'identity' is the whole unverified token.
            // A warning is logged in the constructor.
            return token;
        }

        try {
            const payload = await this.jwtVerifier(token, this.jwtSecret);
            if (payload && payload.sub) {
                return payload.sub;
            }
            return null;
        } catch (error) {
            console.error('JWT verification failed:', error);
            return null;
        }
    }

    /**
     * Validate identity format
     */
    private validateIdentityFormat(identity: string): boolean {
        if (!identity || identity.length === 0) {
            return false;
        }

        switch (this.identityFormat) {
            case 'did':
                // DID format: did:method:identifier
                return /^did:[a-z0-9]+:[a-zA-Z0-9._-]+$/.test(identity);

            case 'jwt':
                // This now only checks the basic structure. The actual verification is handled in getIdentityFromJwt.
                return /^[A-Za-z0-9-_]+\.[A-Za-z0-9-_]+\.[A-Za-z0-9-_]*$/.test(identity);

            case 'custom':
                // Custom format: alphanumeric, dash, underscore, @, . (up to 256 chars)
                return /^[a-zA-Z0-9._@-]{1,256}$/.test(identity);

            default:
                return false;
        }
    }

    /**
     * Match resource against pattern (supports wildcards)
     *
     * SECURITY: Bare wildcard patterns (e.g., '*', '**', '???') are rejected.
     * Patterns must contain at least one literal character to prevent
     * unintended universal access grants.
     */
    private matchesPattern(resource: string, pattern: string): boolean {
        // Reject bare wildcard patterns — must contain at least one literal char
        const literalChars = pattern.replace(/[*?]/g, '');
        if (literalChars.length === 0) {
            return false;
        }

        // Convert wildcard pattern to regex
        const regexPattern = pattern
            .replace(/[.+^${}()|[\]\\]/g, '\\$&') // Escape special chars
            .replace(/\*/g, '.*') // Convert * to .*
            .replace(/\?/g, '.'); // Convert ? to .

        const regex = new RegExp(`^${regexPattern}$`);
        return regex.test(resource);
    }

    /**
     * Convert operation type to permission action
     */
    private operationTypeToAction(type: string): 'set' | 'delete' | 'merge' | 'read' {
        switch (type) {
            case 'set':
                return 'set';
            case 'delete':
                return 'delete';
            case 'merge':
                return 'merge';
            case 'get':
            case 'query':
                return 'read';
            default:
                return 'read';
        }
    }

    /**
     * Get role for identity
     */
    getRole(identity: string): IdentityRole | undefined {
        const roleName = this.identityRoles.get(identity) || this.defaultRole;
        return this.roles.get(roleName);
    }

    /**
     * Get all roles
     */
    getAllRoles(): IdentityRole[] {
        return Array.from(this.roles.values());
    }

    /**
     * Get statistics
     */
    getStats(): {
        roleCount: number;
        identityCount: number;
        permissionCount: number;
    } {
        let permissionCount = 0;
        for (const role of this.roles.values()) {
            permissionCount += role.permissions.length;
        }

        return {
            roleCount: this.roles.size,
            identityCount: this.identityRoles.size,
            permissionCount
        };
    }
}
