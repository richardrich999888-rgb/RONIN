/**
 * KAIRON Core - SessionKey
 * Temporary session keys for delegated operations
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import {
    Permission,
    SessionKeyConfig,
    DEFAULT_SESSION_KEY_CONFIG
} from './types';

/**
 * Session key entry
 */
export interface SessionKeyEntry {
    id: string;
    publicKey: string;
    ownerAddress: string;
    allowedPermissions: Permission[];
    createdAt: number;
    expiresAt: number;
    rateLimit: number;
    usageCount: number;
    lastUsedAt?: number;
    maxValuePerTx?: bigint;
    active: boolean;
}

/**
 * Usage tracking
 */
interface RateLimitWindow {
    windowStart: number;
    count: number;
}

/**
 * SessionKeyManager - Manages temporary session keys
 * 
 * Session keys allow agents to delegate limited permissions
 * for automated operations without exposing their main keys.
 */
export class SessionKeyManager {
    private sessionKeys: Map<string, SessionKeyEntry> = new Map();
    private rateLimitWindows: Map<string, RateLimitWindow> = new Map();
    private config: SessionKeyConfig;
    private keyCounter: number = 0;

    constructor(config: Partial<SessionKeyConfig> = {}) {
        this.config = { ...DEFAULT_SESSION_KEY_CONFIG, ...config };
    }

    /**
     * Create a new session key
     */
    createSessionKey(
        ownerAddress: string,
        publicKey: string,
        permissions: Permission[],
        validityMs?: number,
        maxValuePerTx?: bigint
    ): SessionKeyEntry {
        // Validate permissions
        const allowedPerms = permissions.filter(p =>
            this.config.allowedPermissions.includes(p)
        );

        if (allowedPerms.length === 0) {
            throw new Error('No valid permissions specified');
        }

        const validity = Math.min(
            validityMs || this.config.maxValidityMs,
            this.config.maxValidityMs
        );

        this.keyCounter++;
        const entry: SessionKeyEntry = {
            id: `session_${this.keyCounter}_${Date.now()}`,
            publicKey,
            ownerAddress,
            allowedPermissions: allowedPerms,
            createdAt: Date.now(),
            expiresAt: Date.now() + validity,
            rateLimit: this.config.rateLimit,
            usageCount: 0,
            maxValuePerTx,
            active: true
        };

        this.sessionKeys.set(entry.id, entry);
        console.log(`[SessionKeyManager] Created session key ${entry.id} for ${ownerAddress}`);

        return entry;
    }

    /**
     * Validate and use a session key
     */
    useSessionKey(
        sessionKeyId: string,
        permission: Permission,
        txValue?: bigint
    ): { valid: boolean; reason?: string } {
        const key = this.sessionKeys.get(sessionKeyId);

        if (!key) {
            return { valid: false, reason: 'Session key not found' };
        }

        if (!key.active) {
            return { valid: false, reason: 'Session key is inactive' };
        }

        if (Date.now() > key.expiresAt) {
            key.active = false;
            this.sessionKeys.set(sessionKeyId, key);
            return { valid: false, reason: 'Session key expired' };
        }

        if (!key.allowedPermissions.includes(permission)) {
            return { valid: false, reason: `Permission ${permission} not allowed` };
        }

        // Check value limit
        if (key.maxValuePerTx && txValue && txValue > key.maxValuePerTx) {
            return { valid: false, reason: 'Transaction value exceeds limit' };
        }

        // Check rate limit
        if (!this.checkRateLimit(sessionKeyId)) {
            return { valid: false, reason: 'Rate limit exceeded' };
        }

        // Update usage
        key.usageCount++;
        key.lastUsedAt = Date.now();
        this.sessionKeys.set(sessionKeyId, key);

        return { valid: true };
    }

    /**
     * Revoke a session key
     */
    revokeSessionKey(sessionKeyId: string, revokedBy: string): boolean {
        const key = this.sessionKeys.get(sessionKeyId);

        if (!key) return false;

        // Only owner can revoke
        if (key.ownerAddress !== revokedBy) {
            throw new Error('Only owner can revoke session key');
        }

        key.active = false;
        this.sessionKeys.set(sessionKeyId, key);
        console.log(`[SessionKeyManager] Session key ${sessionKeyId} revoked`);

        return true;
    }

    /**
     * Get session key by ID
     */
    getSessionKey(sessionKeyId: string): SessionKeyEntry | undefined {
        return this.sessionKeys.get(sessionKeyId);
    }

    /**
     * Get all session keys for an owner
     */
    getSessionKeysForOwner(ownerAddress: string): SessionKeyEntry[] {
        return Array.from(this.sessionKeys.values())
            .filter(k => k.ownerAddress === ownerAddress && k.active);
    }

    /**
     * Get active session key count
     */
    getActiveKeyCount(): number {
        return Array.from(this.sessionKeys.values())
            .filter(k => k.active && Date.now() < k.expiresAt).length;
    }

    /**
     * Clean up expired session keys
     */
    cleanupExpired(): number {
        const now = Date.now();
        let cleaned = 0;

        for (const [id, key] of this.sessionKeys) {
            if (key.expiresAt < now) {
                key.active = false;
                this.sessionKeys.set(id, key);
                cleaned++;
            }
        }

        return cleaned;
    }

    // --- Private Methods ---

    private checkRateLimit(sessionKeyId: string): boolean {
        const now = Date.now();
        const windowMs = 60 * 1000; // 1 minute window

        let window = this.rateLimitWindows.get(sessionKeyId);

        if (!window || now - window.windowStart > windowMs) {
            // New window
            window = { windowStart: now, count: 1 };
            this.rateLimitWindows.set(sessionKeyId, window);
            return true;
        }

        const key = this.sessionKeys.get(sessionKeyId);
        if (!key) return false;

        if (window.count >= key.rateLimit) {
            return false;
        }

        window.count++;
        this.rateLimitWindows.set(sessionKeyId, window);
        return true;
    }
}
