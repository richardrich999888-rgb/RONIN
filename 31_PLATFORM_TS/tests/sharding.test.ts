/**
 * KAIRON Platform - Sharding Tests
 * Comprehensive tests for sharding system
 */

import { ShardManager } from '../src/sharding/shard_manager';

describe('ShardManager', () => {
    let shardManager: ShardManager;

    beforeEach(() => {
        shardManager = new ShardManager();
    });

    describe('createShards', () => {
        it('should create shards for tenant', async () => {
            const shards = await shardManager.createShards({
                tenantId: 'tenant1',
                shardCount: 4,
                strategy: 'hash',
            });

            expect(shards.length).toBe(4);
            expect(shards.every(s => s.tenantId === 'tenant1')).toBe(true);
            expect(shards.every(s => s.status === 'active')).toBe(true);
        });

        it('should distribute shards across nodes', async () => {
            const shards = await shardManager.createShards({
                tenantId: 'tenant1',
                shardCount: 6,
                strategy: 'hash',
            });

            const nodeIds = new Set(shards.map(s => s.nodeId));
            expect(nodeIds.size).toBeGreaterThan(1); // Should use multiple nodes
        });
    });

    describe('routeRequest', () => {
        it('should route to correct shard', async () => {
            await shardManager.createShards({
                tenantId: 'tenant1',
                shardCount: 4,
                strategy: 'hash',
            });

            const shard1 = shardManager.routeRequest('tenant1', 'key1');
            const shard2 = shardManager.routeRequest('tenant1', 'key2');

            expect(shard1).toBeDefined();
            expect(shard2).toBeDefined();
        });

        it('should route same key to same shard', async () => {
            await shardManager.createShards({
                tenantId: 'tenant1',
                shardCount: 4,
                strategy: 'hash',
            });

            const shard1 = shardManager.routeRequest('tenant1', 'same-key');
            const shard2 = shardManager.routeRequest('tenant1', 'same-key');

            expect(shard1.id).toBe(shard2.id);
        });

        it('should throw error for non-existent tenant', () => {
            expect(() => {
                shardManager.routeRequest('non-existent', 'key');
            }).toThrow('No shards found');
        });
    });

    describe('migrateShard', () => {
        it('should migrate shard to new node', async () => {
            const shards = await shardManager.createShards({
                tenantId: 'tenant1',
                shardCount: 4,
                strategy: 'hash',
            });

            const shard = shards[0];
            const oldNodeId = shard.nodeId;

            await shardManager.migrateShard(shard.id, 'new_node');

            const updatedShard = shardManager.getShard(shard.id);
            expect(updatedShard?.nodeId).toBe('new_node');
            expect(updatedShard?.nodeId).not.toBe(oldNodeId);
        });
    });

    describe('rebalanceShards', () => {
        it('should rebalance shards across nodes', async () => {
            await shardManager.createShards({
                tenantId: 'tenant1',
                shardCount: 6,
                strategy: 'hash',
            });

            await shardManager.rebalanceShards();

            const status = shardManager.getShardStatus();
            expect(status.length).toBe(6);
        });
    });
});





















