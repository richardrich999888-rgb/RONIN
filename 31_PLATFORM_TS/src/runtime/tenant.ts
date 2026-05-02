/**
 * KAIRON Platform - Tenant Management
 * Multi-tenant isolation and quota enforcement
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Tenant, TenantConfig, TenantQuota, TenantSettings } from '../types';
import { StateStore, OperationLog, CausalOperation } from '@kairon/core';

// Default quotas
const DEFAULT_QUOTA: TenantQuota = {
    maxOperations: 1_000_000,      // 1M operations/month
    maxStorage: 10 * 1024 * 1024 * 1024,  // 10GB
    maxConnections: 100,            // 100 concurrent connections
    maxCollections: 100,            // 100 collections
    maxDocuments: 1_000_000,       // 1M documents per collection
};

const DEFAULT_SETTINGS: TenantSettings = {
    encryptionAtRest: true,
    backupEnabled: true,
    backupFrequency: 'daily',
};

export class TenantManager {
    private tenants: Map<string, Tenant> = new Map();
    private tenantStateStores: Map<string, Map<string, StateStore>> = new Map();
    private tenantOperationLogs: Map<string, Map<string, OperationLog>> = new Map();
    private operationCounts: Map<string, number> = new Map();
    private storageUsage: Map<string, number> = new Map();

    /**
     * Create a new tenant
     */
    async createTenant(config: TenantConfig): Promise<Tenant> {
        const id = this.generateTenantId();
        const slug = config.slug || this.generateSlug(config.name);
        const now = Date.now();

        const tenant: Tenant = {
            id,
            name: config.name,
            slug,
            createdAt: now,
            updatedAt: now,
            quota: { ...DEFAULT_QUOTA, ...config.quota },
            settings: { ...DEFAULT_SETTINGS, ...config.settings },
            status: 'active',
        };

        this.tenants.set(id, tenant);
        this.tenantStateStores.set(id, new Map());
        this.tenantOperationLogs.set(id, new Map());
        this.operationCounts.set(id, 0);
        this.storageUsage.set(id, 0);

        return tenant;
    }

    /**
     * Get tenant by ID
     */
    getTenant(id: string): Tenant | null {
        return this.tenants.get(id) || null;
    }

    /**
     * Get tenant by slug
     */
    getTenantBySlug(slug: string): Tenant | null {
        for (const tenant of this.tenants.values()) {
            if (tenant.slug === slug) {
                return tenant;
            }
        }
        return null;
    }

    /**
     * Update tenant
     */
    async updateTenant(id: string, updates: Partial<Tenant>): Promise<Tenant | null> {
        const tenant = this.tenants.get(id);
        if (!tenant) return null;

        const updated: Tenant = {
            ...tenant,
            ...updates,
            updatedAt: Date.now(),
        };

        this.tenants.set(id, updated);
        return updated;
    }

    /**
     * Delete tenant (soft delete)
     */
    async deleteTenant(id: string): Promise<boolean> {
        const tenant = this.tenants.get(id);
        if (!tenant) return false;

        tenant.status = 'deleted';
        tenant.updatedAt = Date.now();
        return true;
    }

    /**
     * Enforce quota for an operation
     */
    enforceQuota(tenantId: string, operation: CausalOperation): boolean {
        const tenant = this.tenants.get(tenantId);
        if (!tenant || tenant.status !== 'active') {
            return false;
        }

        // Check operation quota
        const currentOps = this.operationCounts.get(tenantId) || 0;
        if (currentOps >= tenant.quota.maxOperations) {
            return false;
        }

        // Check storage quota (estimate)
        const currentStorage = this.storageUsage.get(tenantId) || 0;
        const operationSize = this.estimateOperationSize(operation);
        if (currentStorage + operationSize > tenant.quota.maxStorage) {
            return false;
        }

        // Update counters
        this.operationCounts.set(tenantId, currentOps + 1);
        this.storageUsage.set(tenantId, currentStorage + operationSize);

        return true;
    }

    /**
     * Get isolated state store for tenant namespace
     */
    getStateStore(tenantId: string, namespace: string, nodeId: string): StateStore {
        const stores = this.tenantStateStores.get(tenantId);
        if (!stores) {
            throw new Error(`Tenant ${tenantId} not found`);
        }

        const key = `${namespace}:${nodeId}`;
        if (!stores.has(key)) {
            stores.set(key, new StateStore(nodeId));
        }

        return stores.get(key)!;
    }

    /**
     * Get isolated operation log for tenant namespace
     */
    getOperationLog(tenantId: string, namespace: string, nodeId: string): OperationLog {
        const logs = this.tenantOperationLogs.get(tenantId);
        if (!logs) {
            throw new Error(`Tenant ${tenantId} not found`);
        }

        const key = `${namespace}:${nodeId}`;
        if (!logs.has(key)) {
            logs.set(key, new OperationLog(nodeId));
        }

        return logs.get(key)!;
    }

    /**
     * Get tenant usage statistics
     */
    getUsage(tenantId: string): {
        operations: number;
        storage: number;
        connections: number;
        collections: number;
    } {
        const tenant = this.tenants.get(tenantId);
        if (!tenant) {
            throw new Error(`Tenant ${tenantId} not found`);
        }

        return {
            operations: this.operationCounts.get(tenantId) || 0,
            storage: this.storageUsage.get(tenantId) || 0,
            connections: 0, // TODO: Track active connections
            collections: this.tenantStateStores.get(tenantId)?.size || 0,
        };
    }

    /**
     * List all tenants
     */
    listTenants(): Tenant[] {
        return Array.from(this.tenants.values());
    }

    // Private helpers

    private generateTenantId(): string {
        return `tenant_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
    }

    private generateSlug(name: string): string {
        return name
            .toLowerCase()
            .replace(/[^a-z0-9]+/g, '-')
            .replace(/^-|-$/g, '');
    }

    private estimateOperationSize(operation: CausalOperation): number {
        // Rough estimate: operation metadata + payload
        return JSON.stringify(operation).length;
    }
}

