/**
 * KAIRON - Sharding Manager
 * Partitions data across nodes for billion-user scale
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { createHash } from 'crypto';

export interface ShardConfig {
    totalShards: number;          // Total shard count (power of 2 recommended)
    replicationFactor: number;    // Replicas per shard
    shardingStrategy: 'consistent_hash' | 'range' | 'directory';
    virtualNodes: number;         // Virtual nodes per physical node
}

export interface ShardNode {
    id: string;
    host: string;
    port: number;
    weight: number;               // Capacity weight (1-100)
    zone: string;                 // Availability zone
    status: 'active' | 'draining' | 'offline';
}

export interface ShardAssignment {
    shardId: number;
    primary: ShardNode;
    replicas: ShardNode[];
}

/**
 * Consistent Hash Ring for O(1) shard lookup
 */
class ConsistentHashRing {
    private ring: Map<number, ShardNode> = new Map();
    private sortedHashes: number[] = [];
    private virtualNodes: number;

    constructor(virtualNodes: number = 150) {
        this.virtualNodes = virtualNodes;
    }

    /**
     * Add node to ring with virtual nodes
     */
    addNode(node: ShardNode): void {
        for (let i = 0; i < this.virtualNodes * node.weight; i++) {
            const hash = this.hash(`${node.id}:${i}`);
            this.ring.set(hash, node);
            this.insertSorted(hash);
        }
    }

    /**
     * Remove node from ring
     */
    removeNode(nodeId: string): void {
        const toRemove: number[] = [];
        for (const [hash, node] of this.ring) {
            if (node.id === nodeId) {
                toRemove.push(hash);
            }
        }
        for (const hash of toRemove) {
            this.ring.delete(hash);
            const idx = this.sortedHashes.indexOf(hash);
            if (idx !== -1) this.sortedHashes.splice(idx, 1);
        }
    }

    /**
     * Get node for key - O(log n)
     */
    getNode(key: string): ShardNode | null {
        if (this.ring.size === 0) return null;

        const hash = this.hash(key);

        // Binary search for first hash >= key hash
        let left = 0, right = this.sortedHashes.length;
        while (left < right) {
            const mid = (left + right) >>> 1;
            if (this.sortedHashes[mid] < hash) left = mid + 1;
            else right = mid;
        }

        // Wrap around if needed
        const idx = left >= this.sortedHashes.length ? 0 : left;
        return this.ring.get(this.sortedHashes[idx]) || null;
    }

    /**
     * Get N nodes for replication
     */
    getNodes(key: string, count: number): ShardNode[] {
        if (this.ring.size === 0) return [];

        const nodes: ShardNode[] = [];
        const seen = new Set<string>();
        const hash = this.hash(key);

        let left = 0, right = this.sortedHashes.length;
        while (left < right) {
            const mid = (left + right) >>> 1;
            if (this.sortedHashes[mid] < hash) left = mid + 1;
            else right = mid;
        }

        let idx = left >= this.sortedHashes.length ? 0 : left;

        while (nodes.length < count && seen.size < this.ring.size) {
            const node = this.ring.get(this.sortedHashes[idx]);
            if (node && !seen.has(node.id)) {
                nodes.push(node);
                seen.add(node.id);
            }
            idx = (idx + 1) % this.sortedHashes.length;
        }

        return nodes;
    }

    private hash(key: string): number {
        const h = createHash('md5').update(key).digest();
        return h.readUInt32BE(0);
    }

    private insertSorted(hash: number): void {
        let left = 0, right = this.sortedHashes.length;
        while (left < right) {
            const mid = (left + right) >>> 1;
            if (this.sortedHashes[mid] < hash) left = mid + 1;
            else right = mid;
        }
        this.sortedHashes.splice(left, 0, hash);
    }
}

/**
 * Sharding Manager - Routes operations to correct shard
 */
export class ShardingManager {
    private config: ShardConfig;
    private nodes: Map<string, ShardNode> = new Map();
    private ring: ConsistentHashRing;
    private shardAssignments: Map<number, ShardAssignment> = new Map();

    constructor(config: Partial<ShardConfig> = {}) {
        this.config = {
            totalShards: config.totalShards ?? 256,
            replicationFactor: config.replicationFactor ?? 3,
            shardingStrategy: config.shardingStrategy ?? 'consistent_hash',
            virtualNodes: config.virtualNodes ?? 150
        };
        this.ring = new ConsistentHashRing(this.config.virtualNodes);
    }

    /**
     * Register a node in the cluster
     */
    registerNode(node: ShardNode): void {
        this.nodes.set(node.id, node);
        if (node.status === 'active') {
            this.ring.addNode(node);
        }
        this.rebalanceShards();
    }

    /**
     * Deregister a node (graceful drain)
     */
    deregisterNode(nodeId: string): void {
        const node = this.nodes.get(nodeId);
        if (node) {
            node.status = 'draining';
            this.ring.removeNode(nodeId);
            this.rebalanceShards();
            this.nodes.delete(nodeId);
        }
    }

    /**
     * Get shard ID for a key
     */
    getShardId(key: string): number {
        const hash = createHash('md5').update(key).digest();
        return hash.readUInt32BE(0) % this.config.totalShards;
    }

    /**
     * Get node(s) for a key
     */
    getNodesForKey(key: string): ShardNode[] {
        return this.ring.getNodes(key, this.config.replicationFactor);
    }

    /**
     * Get primary node for a key
     */
    getPrimaryNode(key: string): ShardNode | null {
        return this.ring.getNode(key);
    }

    /**
     * Route operation to correct shard(s)
     */
    routeOperation(key: string, operation: 'read' | 'write'): {
        primary: ShardNode | null;
        replicas: ShardNode[];
        shardId: number;
    } {
        const shardId = this.getShardId(key);
        const nodes = this.getNodesForKey(key);

        return {
            primary: nodes[0] || null,
            replicas: nodes.slice(1),
            shardId
        };
    }

    /**
     * Batch route multiple keys
     */
    batchRoute(keys: string[]): Map<string, ShardNode[]> {
        const routes = new Map<string, ShardNode[]>();
        for (const key of keys) {
            routes.set(key, this.getNodesForKey(key));
        }
        return routes;
    }

    /**
     * Get all nodes
     */
    getAllNodes(): ShardNode[] {
        return Array.from(this.nodes.values());
    }

    /**
     * Get active nodes
     */
    getActiveNodes(): ShardNode[] {
        return Array.from(this.nodes.values()).filter(n => n.status === 'active');
    }

    /**
     * Rebalance shards across nodes
     */
    private rebalanceShards(): void {
        const activeNodes = this.getActiveNodes();
        if (activeNodes.length === 0) return;

        // Assign each shard to nodes
        for (let shardId = 0; shardId < this.config.totalShards; shardId++) {
            const nodes = this.ring.getNodes(`shard:${shardId}`, this.config.replicationFactor);
            if (nodes.length > 0) {
                this.shardAssignments.set(shardId, {
                    shardId,
                    primary: nodes[0],
                    replicas: nodes.slice(1)
                });
            }
        }
    }

    /**
     * Get cluster stats
     */
    getStats(): {
        totalNodes: number;
        activeNodes: number;
        totalShards: number;
        replicationFactor: number;
        shardsPerNode: number;
    } {
        const activeNodes = this.getActiveNodes().length;
        return {
            totalNodes: this.nodes.size,
            activeNodes,
            totalShards: this.config.totalShards,
            replicationFactor: this.config.replicationFactor,
            shardsPerNode: activeNodes > 0 ? Math.ceil(this.config.totalShards / activeNodes) : 0
        };
    }
}

/**
 * User-based Sharding (common pattern)
 */
export class UserShardingManager extends ShardingManager {
    /**
     * Get shard for user ID
     */
    getShardForUser(userId: string): number {
        return this.getShardId(`user:${userId}`);
    }

    /**
     * Get nodes for user
     */
    getNodesForUser(userId: string): ShardNode[] {
        return this.getNodesForKey(`user:${userId}`);
    }

    /**
     * Route user operation
     */
    routeUserOperation(userId: string, key: string): {
        primary: ShardNode | null;
        replicas: ShardNode[];
        shardId: number;
    } {
        // Shard by user, not by key (keeps user data together)
        return this.routeOperation(`user:${userId}`, 'write');
    }
}

/**
 * Geographic Sharding (for global scale)
 */
export class GeoShardingManager extends ShardingManager {
    private regionNodes: Map<string, ShardNode[]> = new Map();

    /**
     * Register node with region
     */
    registerGeoNode(node: ShardNode, region: string): void {
        super.registerNode(node);
        const nodes = this.regionNodes.get(region) || [];
        nodes.push(node);
        this.regionNodes.set(region, nodes);
    }

    /**
     * Get nearest nodes for region
     */
    getNodesForRegion(region: string): ShardNode[] {
        return this.regionNodes.get(region) || [];
    }

    /**
     * Route with region affinity
     */
    routeWithRegion(key: string, preferredRegion: string): {
        primary: ShardNode | null;
        replicas: ShardNode[];
        shardId: number;
    } {
        const shardId = this.getShardId(key);
        const regionNodes = this.getNodesForRegion(preferredRegion);

        if (regionNodes.length > 0) {
            return {
                primary: regionNodes[0],
                replicas: regionNodes.slice(1, this.getStats().replicationFactor),
                shardId
            };
        }

        // Fallback to global routing
        return this.routeOperation(key, 'read');
    }
}
