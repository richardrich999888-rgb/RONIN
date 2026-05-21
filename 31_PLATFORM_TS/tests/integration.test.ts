/**
 * KAIRON Platform - Integration Tests
 * End-to-end integration tests
 */

import { KaironPlatform } from '../src/service/platform';
import { TenantManager } from '../src/runtime/tenant';
import { AuthService } from '../src/auth/auth_service';
import { IndexManager } from '../src/indexing/index_manager';
import { ShardManager } from '../src/sharding/shard_manager';

describe('Platform Integration', () => {
    let platform: KaironPlatform;

    beforeEach(async () => {
        platform = new KaironPlatform({
            jwtSecret: 'test-secret',
        });
        await platform.initialize();
    });

    it('should create tenant and authenticate', async () => {
        // Create tenant
        const tenant = await platform.createTenant({
            name: 'Test Company',
            slug: 'test-company',
        });

        expect(tenant).toBeDefined();
        expect(tenant.id).toBeDefined();

        // Create user
        const authService = platform.getAuthService();
        const user = await authService.createUser(tenant.id, 'user@test.com', 'Test User');

        expect(user).toBeDefined();
        expect(user.tenantId).toBe(tenant.id);

        // Create API key
        const apiKey = await authService.createAPIKey(tenant.id, {
            name: 'Test API Key',
        });

        expect(apiKey).toBeDefined();

        // Authenticate with API key
        const authResult = await authService.authenticateAPIKey(apiKey.key);
        expect('error' in authResult).toBe(false);
    });

    it('should handle full workflow: tenant -> shard -> index -> query', async () => {
        // Create tenant
        const tenant = await platform.createTenant({ name: 'Workflow Test' });

        // Create shards
        const shardManager = new ShardManager();
        const shards = await shardManager.createShards({
            tenantId: tenant.id,
            shardCount: 2,
            strategy: 'hash',
        });

        expect(shards.length).toBe(2);

        // Create index
        const indexManager = new IndexManager();
        const index = await indexManager.createIndex('users', 'email', 'btree');

        expect(index).toBeDefined();

        // Update index
        await indexManager.updateIndex(index.id, [
            { type: 'set', key: 'users:1:email', value: { type: 'scalar', value: 'user1@test.com' } as any },
        ]);

        // Query index
        const results = await indexManager.queryIndex(index.id, {
            collection: 'users',
            filter: { eq: 'user1@test.com' },
        });

        expect(results.length).toBeGreaterThan(0);
    });

    it('should handle sync operations', async () => {
        const tenant = await platform.createTenant({ name: 'Sync Test' });

        const syncResult = await platform.sync(tenant.id, 'namespace1', [
            {
                id: 'op1',
                type: 'set',
                key: 'test:key',
                payload: { type: 'scalar', value: 'test' } as any,
                clock: { wallTime: Date.now(), logical: 0, nodeId: 'node1' },
                identity: 'user1',
                deps: [],
            },
        ] as any); // Type cast for HLC compatibility

        expect(syncResult.applied).toBeGreaterThan(0);
        expect(syncResult.clock).toBeDefined();
    });

    it('should handle health checks', async () => {
        const health = await platform.getHealth();

        expect(health).toBeDefined();
        expect(health.status).toMatch(/healthy|degraded|unhealthy/);
        expect(health.checks).toBeDefined();
        expect(Array.isArray(health.checks)).toBe(true);
    });
});

describe('Stress Tests', () => {
    let platform: KaironPlatform;

    beforeEach(async () => {
        platform = new KaironPlatform({
            jwtSecret: 'test-secret',
        });
        await platform.initialize();
    });

    it('should handle 1000 operations', async () => {
        const tenant = await platform.createTenant({ name: 'Stress Test' });

        const operations = Array.from({ length: 1000 }, (_, i) => ({
            id: `op${i}`,
            type: 'set' as const,
            key: `test:key${i}`,
            payload: { type: 'scalar' as const, value: `value${i}` } as any,
            clock: { wallTime: Date.now() + i, logical: 0, nodeId: 'node1' },
            identity: 'user1',
            deps: [],
        }));

        const syncResult = await platform.sync(tenant.id, 'namespace1', operations as any); // Type cast for HLC compatibility

        expect(syncResult.applied).toBeGreaterThan(0);
    });

    it('should handle concurrent tenant creation', async () => {
        const promises = Array.from({ length: 10 }, (_, i) =>
            platform.createTenant({ name: `Concurrent Test ${i}` })
        );

        const tenants = await Promise.all(promises);

        expect(tenants.length).toBe(10);
        expect(new Set(tenants.map(t => t.id)).size).toBe(10); // All unique
    });
});





















