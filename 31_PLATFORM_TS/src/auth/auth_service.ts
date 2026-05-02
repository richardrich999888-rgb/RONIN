/**
 * KAIRON Platform - Authentication Service
 * JWT, OAuth2, API keys, and RBAC
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import * as jwt from 'jsonwebtoken';
import * as bcrypt from 'bcrypt';
import { User, Tenant, AuthResult, APIKey, APIKeyConfig, Permission, Role } from '../types';

export interface AuthConfig {
    jwtSecret: string;
    jwtExpiresIn: string;
    apiKeyPrefix?: string;
}

export class AuthService {
    private users: Map<string, User> = new Map();
    private apiKeys: Map<string, APIKey> = new Map();
    private apiKeyHashes: Map<string, string> = new Map(); // hash -> keyId
    private roles: Map<string, Role> = new Map();
    private config: AuthConfig;

    constructor(config: AuthConfig) {
        this.config = config;
        this.initializeDefaultRoles();
    }

    /**
     * Authenticate with JWT token
     */
    async authenticateJWT(token: string): Promise<AuthResult> {
        try {
            const payload = jwt.verify(token, this.config.jwtSecret) as any;

            const user = this.users.get(payload.userId);
            if (!user || user.status !== 'active') {
                return { error: 'User not found or inactive', code: 'USER_NOT_FOUND' };
            }

            // Get tenant (would come from database in production)
            const tenant = { id: user.tenantId } as Tenant; // Simplified

            const permissions = this.getUserPermissions(user);

            return {
                user,
                tenant,
                permissions,
                expiresAt: payload.exp * 1000,
                token,
            };
        } catch (error: any) {
            return { error: 'Invalid token', code: 'INVALID_TOKEN' };
        }
    }

    /**
     * Authenticate with API key
     */
    async authenticateAPIKey(key: string): Promise<AuthResult> {
        // Hash the provided key
        const keyHash = await this.hashAPIKey(key);
        const keyId = this.apiKeyHashes.get(keyHash);

        if (!keyId) {
            return { error: 'Invalid API key', code: 'INVALID_KEY' };
        }

        const apiKey = this.apiKeys.get(keyId);
        if (!apiKey || apiKey.status !== 'active') {
            return { error: 'API key revoked or not found', code: 'KEY_REVOKED' };
        }

        // Check expiration
        if (apiKey.expiresAt && apiKey.expiresAt < Date.now()) {
            return { error: 'API key expired', code: 'KEY_EXPIRED' };
        }

        // Update last used
        apiKey.lastUsedAt = Date.now();

        // Get user (API keys are associated with tenants, not users)
        const user = {
            id: `api_${keyId}`,
            email: `api@${apiKey.tenantId}`,
            name: apiKey.name,
            tenantId: apiKey.tenantId,
            roles: [],
            createdAt: apiKey.createdAt,
            status: 'active' as const,
        };

        const tenant = { id: apiKey.tenantId } as Tenant; // Simplified

        return {
            user,
            tenant,
            permissions: apiKey.permissions,
            expiresAt: apiKey.expiresAt || Date.now() + 365 * 24 * 60 * 60 * 1000,
            token: key,
        };
    }

    /**
     * Create API key
     */
    async createAPIKey(tenantId: string, config: APIKeyConfig): Promise<APIKey> {
        const key = this.generateAPIKey();
        const keyHash = await this.hashAPIKey(key);
        const id = `key_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;

        const apiKey: APIKey = {
            id,
            key, // Only shown once
            keyHash,
            name: config.name,
            tenantId,
            permissions: config.permissions || [],
            createdAt: Date.now(),
            expiresAt: config.expiresAt,
            status: 'active',
        };

        this.apiKeys.set(id, apiKey);
        this.apiKeyHashes.set(keyHash, id);

        return apiKey;
    }

    /**
     * Revoke API key
     */
    async revokeAPIKey(keyId: string): Promise<boolean> {
        const apiKey = this.apiKeys.get(keyId);
        if (!apiKey) return false;

        apiKey.status = 'revoked';
        return true;
    }

    /**
     * Authorize user action
     */
    async authorize(user: User, resource: string, action: string): Promise<boolean> {
        const permissions = this.getUserPermissions(user);

        for (const perm of permissions) {
            if (this.matchesResource(perm.resource, resource)) {
                if (perm.actions.includes('*') || perm.actions.includes(action)) {
                    return true;
                }
            }
        }

        return false;
    }

    /**
     * Create JWT token for user
     */
    async createToken(user: User): Promise<string> {
        const payload = {
            userId: user.id,
            tenantId: user.tenantId,
            email: user.email,
            roles: user.roles.map(r => r.name),
        };

        return jwt.sign(payload, this.config.jwtSecret, {
            expiresIn: this.config.jwtExpiresIn || '24h',
        } as jwt.SignOptions);
    }

    /**
     * Create user
     */
    async createUser(tenantId: string, email: string, name: string, roles: string[] = ['user']): Promise<User> {
        const id = `user_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;

        const user: User = {
            id,
            email,
            name,
            tenantId,
            roles: roles.map(roleName => this.roles.get(roleName)!).filter(Boolean),
            createdAt: Date.now(),
            status: 'active',
        };

        this.users.set(id, user);
        return user;
    }

    /**
     * Get user by ID
     */
    getUser(userId: string): User | null {
        return this.users.get(userId) || null;
    }

    /**
     * Get API key by ID
     */
    getAPIKey(keyId: string): APIKey | null {
        return this.apiKeys.get(keyId) || null;
    }

    /**
     * List API keys for tenant
     */
    listAPIKeys(tenantId: string): APIKey[] {
        return Array.from(this.apiKeys.values())
            .filter(key => key.tenantId === tenantId)
            .map(key => ({ ...key, key: '***' })); // Hide actual key
    }

    // Private helpers

    private getUserPermissions(user: User): Permission[] {
        const permissions: Permission[] = [];

        for (const role of user.roles) {
            permissions.push(...role.permissions);
        }

        return permissions;
    }

    private matchesResource(pattern: string, resource: string): boolean {
        if (pattern === '*' || pattern === resource) return true;

        // Simple wildcard matching: "collections:*" matches "collections:users"
        const patternParts = pattern.split(':');
        const resourceParts = resource.split(':');

        if (patternParts.length !== resourceParts.length) return false;

        for (let i = 0; i < patternParts.length; i++) {
            if (patternParts[i] !== '*' && patternParts[i] !== resourceParts[i]) {
                return false;
            }
        }

        return true;
    }

    private generateAPIKey(): string {
        const prefix = this.config.apiKeyPrefix || 'kairon';
        const bytes = new Uint8Array(32);
        crypto.getRandomValues(bytes);
        const random = Array.from(bytes)
            .map(b => b.toString(16).padStart(2, '0'))
            .join('');
        return `${prefix}_${random}`;
    }

    private async hashAPIKey(key: string): Promise<string> {
        // Use SHA-256 for API key hashing
        const encoder = new TextEncoder();
        const data = encoder.encode(key);
        const hashBuffer = await crypto.subtle.digest('SHA-256', data);
        const hashArray = Array.from(new Uint8Array(hashBuffer));
        return hashArray.map(b => b.toString(16).padStart(2, '0')).join('');
    }

    private initializeDefaultRoles(): void {
        // Admin role
        this.roles.set('admin', {
            id: 'admin',
            name: 'admin',
            permissions: [
                { resource: '*', actions: ['*'] },
            ],
        });

        // Editor role
        this.roles.set('editor', {
            id: 'editor',
            name: 'editor',
            permissions: [
                { resource: 'collections:*', actions: ['read', 'write', 'delete'] },
                { resource: 'documents:*', actions: ['read', 'write', 'delete'] },
                { resource: 'sync:*', actions: ['read', 'write'] },
            ],
        });

        // Viewer role
        this.roles.set('viewer', {
            id: 'viewer',
            name: 'viewer',
            permissions: [
                { resource: 'collections:*', actions: ['read'] },
                { resource: 'documents:*', actions: ['read'] },
                { resource: 'sync:*', actions: ['read'] },
            ],
        });

        // User role (default)
        this.roles.set('user', {
            id: 'user',
            name: 'user',
            permissions: [
                { resource: 'documents:*', actions: ['read', 'write'] },
            ],
        });
    }
}

