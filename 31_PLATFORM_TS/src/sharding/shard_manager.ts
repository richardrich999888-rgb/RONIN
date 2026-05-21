/**
 * KAIRON Platform - Shard Manager
 * Horizontal sharding for scale
 */

import { Tenant } from '../types';

export interface Shard {
    id: string;
    tenantId: string;
    range: { start: string; end: string };
    nodeId: string;
    status: 'active' | 'migrating' | 'inactive';
    createdAt: number;
}

export interface ShardConfig {
    tenantId: string;
    shardCount: number;
    strategy: 'hash' | 'range';
}

export class ShardManager {
    private shards: Map<string, Shard> = new Map();
    private shardNodes: Map<string, string[]> = new Map(); // nodeId -> shardIds

    /**
     * Create shards for tenant
     */
    async createShards(config: ShardConfig): Promise<Shard[]> {
        const shards: Shard[] = [];
        const shardSize = 256 / config.shardCount; // Assuming 256 hash space

        for (let i = 0; i < config.shardCount; i++) {
            const start = this.hashToKey(i * shardSize);
            const end = this.hashToKey((i + 1) * shardSize - 1);
            const nodeId = `node_${i % 3}`; // Distribute across 3 nodes

            const shard: Shard = {
                id: `shard_${config.tenantId}_${i}`,
                tenantId: config.tenantId,
                range: { start, end },
                nodeId,
                status: 'active',
                createdAt: Date.now(),
            };

            this.shards.set(shard.id, shard);
            
            // Track shards per node
            if (!this.shardNodes.has(nodeId)) {
                this.shardNodes.set(nodeId, []);
            }
            this.shardNodes.get(nodeId)!.push(shard.id);

            shards.push(shard);
        }

        return shards;
    }

    /**
     * Route key to shard
     */
    routeRequest(tenantId: string, key: string): Shard {
        const shards = Array.from(this.shards.values())
            .filter(s => s.tenantId === tenantId && s.status === 'active');

        if (shards.length === 0) {
            throw new Error(`No shards found for tenant ${tenantId}`);
        }

        // Hash-based routing
        const hash = this.hashKey(key);
        const shardIndex = hash % shards.length;
        return shards[shardIndex];
    }

    /**
     * Get shard by ID
     */
    getShard(shardId: string): Shard | null {
        return this.shards.get(shardId) || null;
    }

    /**
     * List shards for tenant
     */
    listShards(tenantId: string): Shard[] {
        return Array.from(this.shards.values())
            .filter(s => s.tenantId === tenantId);
    }

    /**
     * Get shard status
     */
    getShardStatus(): Array<{ shardId: string; nodeId: string; status: string; keyCount: number }> {
        return Array.from(this.shards.values()).map(shard => ({
            shardId: shard.id,
            nodeId: shard.nodeId,
            status: shard.status,
            keyCount: 0, // Would be tracked in production
        }));
    }

    /**
     * Rebalance shards
     */
    async rebalanceShards(): Promise<void> {
        // Simple rebalancing - in production would use more sophisticated algorithm
        const nodes = Array.from(this.shardNodes.keys());
        const allShards = Array.from(this.shards.values());

        // Redistribute shards evenly
        allShards.forEach((shard, index) => {
            const targetNode = nodes[index % nodes.length];
            shard.nodeId = targetNode;
        });
    }

    /**
     * Migrate shard to new node
     */
    async migrateShard(shardId: string, targetNodeId: string): Promise<void> {
        const shard = this.shards.get(shardId);
        if (!shard) {
            throw new Error(`Shard ${shardId} not found`);
        }

        shard.status = 'migrating';
        
        // In production, would copy data here
        await new Promise(resolve => setTimeout(resolve, 100));

        // Remove from old node
        const oldNodeShards = this.shardNodes.get(shard.nodeId);
        if (oldNodeShards) {
            const index = oldNodeShards.indexOf(shardId);
            if (index !== -1) {
                oldNodeShards.splice(index, 1);
            }
        }

        // Add to new node
        shard.nodeId = targetNodeId;
        if (!this.shardNodes.has(targetNodeId)) {
            this.shardNodes.set(targetNodeId, []);
        }
        this.shardNodes.get(targetNodeId)!.push(shardId);

        shard.status = 'active';
    }

    // Private helpers

    private hashKey(key: string): number {
        // Simple hash function
        let hash = 0;
        for (let i = 0; i < key.length; i++) {
            hash = ((hash << 5) - hash) + key.charCodeAt(i);
            hash = hash & hash; // Convert to 32-bit integer
        }
        return Math.abs(hash);
    }

    private hashToKey(hash: number): string {
        return hash.toString(16).padStart(2, '0');
    }
}





















