/**
 * KAIRON Platform - Tenant Management Tests
 * Comprehensive tests for multi-tenant platform
 */

import { TenantManager } from '../src/runtime/tenant';
import { CausalOperation, StateStore, OperationLog } from '@kairon/core';

describe('TenantManager', () => {
    let tenantManager: TenantManager;

    beforeEach(() => {
        tenantManager = new TenantManager();
    });

    describe('createTenant', () => {
        it('should create a tenant with default quota', async () => {
            const tenant = await tenantManager.createTenant({
                name: 'Test Company',
                slug: 'test-company',
            });

            expect(tenant).toBeDefined();
            expect(tenant.id).toMatch(/^tenant_/);
            expect(tenant.name).toBe('Test Company');
            expect(tenant.slug).toBe('test-company');
            expect(tenant.quota.maxOperations).toBe(1_000_000);
            expect(tenant.quota.maxStorage).toBe(10 * 1024 * 1024 * 1024);
            expect(tenant.status).toBe('active');
        });

        it('should create tenant with custom quota', async () => {
            const tenant = await tenantManager.createTenant({
                name: 'Enterprise Corp',
                quota: {
                    maxOperations: 10_000_000,
                    maxStorage: 100 * 1024 * 1024 * 1024,
                    maxConnections: 1000,
                    maxCollections: 500,
                    maxDocuments: 10_000_000,
                },
            });

            expect(tenant.quota.maxOperations).toBe(10_000_000);
            expect(tenant.quota.maxStorage).toBe(100 * 1024 * 1024 * 1024);
        });

        it('should generate unique tenant IDs', async () => {
            const tenant1 = await tenantManager.createTenant({ name: 'Company 1' });
            const tenant2 = await tenantManager.createTenant({ name: 'Company 2' });

            expect(tenant1.id).not.toBe(tenant2.id);
        });

        it('should generate slug from name if not provided', async () => {
            const tenant = await tenantManager.createTenant({
                name: 'My Awesome Company',
            });

            expect(tenant.slug).toBe('my-awesome-company');
        });
    });

    describe('enforceQuota', () => {
        it('should allow operation within quota', async () => {
            const tenant = await tenantManager.createTenant({ name: 'Test' });
            const operation: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'test:key',
                payload: { type: 'scalar', value: 'test' } as any,
                clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                identity: 'user1',
                deps: [],
                hash: 'hash1',
            };

            const allowed = tenantManager.enforceQuota(tenant.id, operation);
            expect(allowed).toBe(true);
        });

        it('should reject operation exceeding quota', async () => {
            const tenant = await tenantManager.createTenant({
                name: 'Test',
                quota: { maxOperations: 0, maxStorage: 100, maxConnections: 10, maxCollections: 10, maxDocuments: 100 },
            });

            const operation: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'test:key',
                payload: { type: 'scalar', value: 'test' } as any,
                clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                identity: 'user1',
                deps: [],
                hash: 'hash1',
            };

            const allowed = tenantManager.enforceQuota(tenant.id, operation);
            expect(allowed).toBe(false);
        });

        it('should reject operation for suspended tenant', async () => {
            const tenant = await tenantManager.createTenant({ name: 'Test' });
            await tenantManager.updateTenant(tenant.id, { status: 'suspended' });

            const operation: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'test:key',
                payload: { type: 'scalar', value: 'test' } as any,
                clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                identity: 'user1',
                deps: [],
                hash: 'hash1',
            };

            const allowed = tenantManager.enforceQuota(tenant.id, operation);
            expect(allowed).toBe(false);
        });
    });

    describe('getStateStore', () => {
        it('should create isolated state store per namespace', async () => {
            const tenant = await tenantManager.createTenant({ name: 'Test' });
            const nodeId = 'node1';

            const store1 = tenantManager.getStateStore(tenant.id, 'namespace1', nodeId);
            const store2 = tenantManager.getStateStore(tenant.id, 'namespace2', nodeId);

            expect(store1).toBeDefined();
            expect(store2).toBeDefined();
            expect(store1).not.toBe(store2);
        });

        it('should throw error for non-existent tenant', () => {
            expect(() => {
                tenantManager.getStateStore('non-existent', 'namespace', 'node1');
            }).toThrow('Tenant non-existent not found');
        });
    });

    describe('getUsage', () => {
        it('should return usage statistics', async () => {
            const tenant = await tenantManager.createTenant({ name: 'Test' });
            
            // Perform some operations
            const operation: CausalOperation = {
                id: 'op1',
                type: 'set',
                key: 'test:key',
                payload: { type: 'scalar', value: 'test' } as any,
                clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                identity: 'user1',
                deps: [],
                hash: 'hash1',
            };

            tenantManager.enforceQuota(tenant.id, operation);

            const usage = tenantManager.getUsage(tenant.id);
            expect(usage.operations).toBeGreaterThan(0);
            expect(usage.storage).toBeGreaterThan(0);
        });
    });
});

