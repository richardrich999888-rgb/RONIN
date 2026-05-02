/**
 * KAIRON Platform - Core Types
 * Multi-tenant platform infrastructure types
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HLC, Value } from '@kairon/core';

// ═══════════════════════════════════════════════════════════════════════════════
// TENANT TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface Tenant {
    id: string;
    name: string;
    slug: string;
    createdAt: number;
    updatedAt: number;
    quota: TenantQuota;
    settings: TenantSettings;
    status: 'active' | 'suspended' | 'deleted';
}

export interface TenantQuota {
    maxOperations: number;      // Per month
    maxStorage: number;         // Bytes
    maxConnections: number;     // Concurrent
    maxCollections: number;     // Total collections
    maxDocuments: number;       // Per collection
}

export interface TenantSettings {
    region?: string;
    dataResidency?: string;
    encryptionAtRest: boolean;
    backupEnabled: boolean;
    backupFrequency: 'hourly' | 'daily' | 'weekly';
}

export interface TenantConfig {
    name: string;
    slug?: string;
    quota?: Partial<TenantQuota>;
    settings?: Partial<TenantSettings>;
}

// ═══════════════════════════════════════════════════════════════════════════════
// USER & AUTHENTICATION TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface User {
    id: string;
    email: string;
    name: string;
    tenantId: string;
    roles: Role[];
    createdAt: number;
    lastLoginAt?: number;
    status: 'active' | 'suspended' | 'deleted';
}

export interface Role {
    id: string;
    name: string;
    permissions: Permission[];
}

export interface Permission {
    resource: string;
    actions: string[];
}

export type AuthResult = {
    user: User;
    tenant: Tenant;
    permissions: Permission[];
    expiresAt: number;
    token: string;
} | {
    error: string;
    code: string;
};

export interface APIKey {
    id: string;
    key: string;              // Only shown once on creation
    keyHash: string;          // Stored hash
    name: string;
    tenantId: string;
    permissions: Permission[];
    createdAt: number;
    lastUsedAt?: number;
    expiresAt?: number;
    status: 'active' | 'revoked';
}

export interface APIKeyConfig {
    name: string;
    permissions?: Permission[];
    expiresAt?: number;
}

// ═══════════════════════════════════════════════════════════════════════════════
// API TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface APIRequest {
    method: string;
    path: string;
    headers: Record<string, string>;
    body?: any;
    query?: Record<string, string>;
    tenantId: string;
    userId?: string;
}

export interface APIResponse {
    status: number;
    headers?: Record<string, string>;
    body: any;
}

// ═══════════════════════════════════════════════════════════════════════════════
// SYNC TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface SyncOperation {
    id: string;
    type: 'set' | 'delete' | 'merge' | 'compute';
    key: string;
    payload: Value;
    clock: HLC;
    identity: string;
    deps: string[];
}

export interface SyncResult {
    applied: number;
    clock: HLC;
    conflicts?: Conflict[];
}

export interface Conflict {
    key: string;
    local: Value;
    remote: Value;
    localClock: HLC;
    remoteClock: HLC;
}

// ═══════════════════════════════════════════════════════════════════════════════
// STORAGE TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface State {
    [key: string]: Value;
}

export interface Snapshot {
    id: string;
    tenantId: string;
    namespace: string;
    state: State;
    clock: HLC;
    createdAt: number;
    size: number;
}

export interface Backup {
    id: string;
    tenantId: string;
    snapshots: Snapshot[];
    createdAt: number;
    size: number;
}

// ═══════════════════════════════════════════════════════════════════════════════
// MONITORING TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface Metric {
    name: string;
    value: number;
    labels: Record<string, string>;
    timestamp: number;
}

export interface HealthStatus {
    status: 'healthy' | 'degraded' | 'unhealthy';
    checks: HealthCheck[];
    timestamp: number;
}

export interface HealthCheck {
    name: string;
    status: 'pass' | 'fail' | 'warn';
    message?: string;
    latency?: number;
}





















