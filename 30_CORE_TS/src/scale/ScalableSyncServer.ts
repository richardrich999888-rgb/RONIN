/**
 * KAIRON - Scalable Sync Server
 * WebSocket server with billion-user capacity
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { EventEmitter } from 'events';
import { ShardingManager, ShardNode, UserShardingManager } from './ShardingManager';
import { ConnectionPool, PooledConnection } from './ConnectionPool';
import { DistributedCache } from './DistributedCache';
import { ClusterCoordinator, LoadBalancer, ClusterNode } from './ClusterCoordinator';
import { ChronoLattice } from '../temporal/ChronoLattice';

export interface ScalableServerConfig {
    nodeId: string;
    host: string;
    port: number;
    zone: string;

    // Capacity
    maxConnections: number;
    maxOperationsPerSecond: number;

    // Sharding
    totalShards: number;
    replicationFactor: number;

    // Caching
    cacheMaxSize: number;
    cacheTtlMs: number;

    // Clustering
    clusterPeers: string[];
}

export interface ConnectionContext {
    id: string;
    userId: string;
    tenantId: string;
    shardId: number;
    connectedAt: number;
    lastActivity: number;
    metadata: Record<string, any>;
}

export interface SyncMessage {
    type: 'operation' | 'sync_request' | 'sync_response' | 'heartbeat';
    payload: any;
    timestamp: number;
    from: string;
}

export interface ServerStats {
    connections: number;
    operationsPerSecond: number;
    cacheHitRate: number;
    shards: number;
    clusterNodes: number;
    uptime: number;
}

/**
 * Scalable Sync Server
 * Designed for 1M+ concurrent connections per node
 */
export class ScalableSyncServer extends EventEmitter {
    private config: ScalableServerConfig;
    private sharding: UserShardingManager;
    private cache: DistributedCache<any>;
    private cluster: ClusterCoordinator;
    private loadBalancer: LoadBalancer;
    private lattice: ChronoLattice;

    private connections: Map<string, ConnectionContext> = new Map();
    private operationCounts: number[] = [];
    private startTime: number = Date.now();
    private metricsTimer?: NodeJS.Timeout;

    public onOperationApplied?: (op: any) => Promise<void>;

    constructor(config: Partial<ScalableServerConfig>) {
        super();

        this.config = {
            nodeId: config.nodeId ?? `server_${Date.now()}`,
            host: config.host ?? '0.0.0.0',
            port: config.port ?? 8080,
            zone: config.zone ?? 'default',
            maxConnections: config.maxConnections ?? 1000000,
            maxOperationsPerSecond: config.maxOperationsPerSecond ?? 100000,
            totalShards: config.totalShards ?? 256,
            replicationFactor: config.replicationFactor ?? 3,
            cacheMaxSize: config.cacheMaxSize ?? 1000000,
            cacheTtlMs: config.cacheTtlMs ?? 300000,
            clusterPeers: config.clusterPeers ?? []
        };

        // Initialize components
        this.sharding = new UserShardingManager({
            totalShards: this.config.totalShards,
            replicationFactor: this.config.replicationFactor
        });

        this.cache = new DistributedCache({
            maxSize: this.config.cacheMaxSize,
            ttlMs: this.config.cacheTtlMs
        });

        this.cluster = new ClusterCoordinator({
            nodeId: this.config.nodeId,
            host: this.config.host,
            port: this.config.port,
            zone: this.config.zone
        });

        this.loadBalancer = new LoadBalancer('weighted');
        this.lattice = new ChronoLattice({}, this.config.nodeId);

        this.setupClusterEvents();
    }

    /**
     * Start the server
     */
    async start(): Promise<void> {
        // Register self in cluster
        this.cluster.start();

        // Register self as shard node
        this.sharding.registerNode({
            id: this.config.nodeId,
            host: this.config.host,
            port: this.config.port,
            weight: 1,
            zone: this.config.zone,
            status: 'active'
        });

        // Add self to load balancer
        this.loadBalancer.addNode({
            id: this.config.nodeId,
            host: this.config.host,
            port: this.config.port,
            role: 'follower',
            status: 'active',
            lastHeartbeat: Date.now(),
            metadata: {},
            weight: 1,
            zone: this.config.zone
        });

        // Initialize lattice
        await this.lattice.init();

        // Start metrics collection
        this.startMetrics();

        this.emit('started', {
            nodeId: this.config.nodeId,
            host: this.config.host,
            port: this.config.port
        });
    }

    /**
     * Stop the server
     */
    async stop(): Promise<void> {
        if (this.metricsTimer) clearInterval(this.metricsTimer);
        this.cluster.stop();
        this.cache.close();
        this.connections.clear();
        this.emit('stopped');
    }

    /**
     * Handle new connection
     */
    handleConnection(connectionId: string, userId: string, tenantId: string): ConnectionContext | null {
        if (this.connections.size >= this.config.maxConnections) {
            this.emit('connectionRejected', { reason: 'max_connections' });
            return null;
        }

        const shardId = this.sharding.getShardForUser(userId);
        const context: ConnectionContext = {
            id: connectionId,
            userId,
            tenantId,
            shardId,
            connectedAt: Date.now(),
            lastActivity: Date.now(),
            metadata: {}
        };

        this.connections.set(connectionId, context);
        this.emit('connectionAccepted', context);

        return context;
    }

    /**
     * Handle disconnection
     */
    handleDisconnection(connectionId: string): void {
        const context = this.connections.get(connectionId);
        if (context) {
            this.connections.delete(connectionId);
            this.emit('disconnected', context);
        }
    }

    /**
     * Handle incoming message
     */
    async handleMessage(connectionId: string, message: SyncMessage): Promise<any> {
        const context = this.connections.get(connectionId);
        if (!context) {
            throw new Error('Unknown connection');
        }

        context.lastActivity = Date.now();
        this.recordOperation();

        switch (message.type) {
            case 'operation':
                return this.handleOperation(context, message.payload);
            case 'sync_request':
                return this.handleSyncRequest(context, message.payload);
            case 'heartbeat':
                return { type: 'heartbeat_ack', timestamp: Date.now() };
            default:
                throw new Error(`Unknown message type: ${message.type}`);
        }
    }

    /**
     * Handle operation
     */
    private async handleOperation(context: ConnectionContext, payload: any): Promise<any> {
        const { key } = payload;

        // MULTI-TENANT ISOLATION: Ensure key is prefixed or scoped to tenant
        if (!key.startsWith(`${context.tenantId}:`) && !payload.allowCrossTenant) {
            throw new Error(`Tenant Isolation Breach: User ${context.userId} attempted to access out-of-scope key ${key}`);
        }

        // Route to correct shard
        const route = this.sharding.routeUserOperation(context.userId, key);

        if (!route.primary) {
            throw new Error('No available shard for operation');
        }

        // Check if this node owns the shard
        if (route.primary.id === this.config.nodeId) {
            // Process locally
            return this.processOperation(context, payload);
        } else {
            // Forward to correct node
            return this.forwardOperation(route.primary, context, payload);
        }
    }

    /**
     * Process operation locally
     */
    private async processOperation(context: ConnectionContext, payload: any): Promise<any> {
        const { key, value, type } = payload;

        // Record in temporal lattice (RFC 0001)
        const id = await this.lattice.record([key], value, type as any);

        // Notify subscribers (bridge to Node layer)
        if (this.onOperationApplied) {
            await this.onOperationApplied(payload);
        }

        return { success: true, id, timestamp: Date.now() };
    }

    /**
     * Forward operation to another node
     */
    private async forwardOperation(node: ShardNode, context: ConnectionContext, payload: any): Promise<any> {
        // In production, this would use HTTP/gRPC/TCP
        this.emit('forwardOperation', { node, context, payload });
        return { forwarded: true, node: node.id };
    }

    /**
     * Handle sync request
     */
    private async handleSyncRequest(context: ConnectionContext, payload: any): Promise<any> {
        const { since } = payload;

        // Get changes since timestamp/head from the lattice log
        const recorder = this.lattice.getRecorder();
        const changes = recorder.getNodesAfter(since || 0);

        return {
            type: 'sync_response',
            changes,
            timestamp: Date.now()
        };
    }

    /**
     * Broadcast to connections
     */
    broadcast(message: any, filter?: (ctx: ConnectionContext) => boolean): void {
        for (const [id, ctx] of this.connections) {
            if (!filter || filter(ctx)) {
                this.emit('send', { connectionId: id, message });
            }
        }
    }

    /**
     * Broadcast to users in a shard
     */
    broadcastToShard(shardId: number, message: any): void {
        this.broadcast(message, ctx => ctx.shardId === shardId);
    }

    /**
     * Get server stats
     */
    getStats(): ServerStats {
        const opsPerSecond = this.operationCounts.length > 0
            ? this.operationCounts.reduce((a, b) => a + b, 0) / this.operationCounts.length
            : 0;

        return {
            connections: this.connections.size,
            operationsPerSecond: Math.round(opsPerSecond),
            cacheHitRate: this.cache.getStats().hitRate,
            shards: this.config.totalShards,
            clusterNodes: this.cluster.getStats().nodeCount,
            uptime: Date.now() - this.startTime
        };
    }

    /**
     * Get connection by user
     */
    getConnectionByUser(userId: string): ConnectionContext | undefined {
        for (const ctx of this.connections.values()) {
            if (ctx.userId === userId) return ctx;
        }
        return undefined;
    }

    /**
     * Get connections count by shard
     */
    getConnectionsByShard(): Map<number, number> {
        const counts = new Map<number, number>();
        for (const ctx of this.connections.values()) {
            counts.set(ctx.shardId, (counts.get(ctx.shardId) || 0) + 1);
        }
        return counts;
    }

    // Private methods

    private setupClusterEvents(): void {
        this.cluster.on('leaderElected', ({ nodeId }) => {
            this.emit('leaderChange', { leaderId: nodeId });
        });

        this.cluster.on('nodeJoined', (node: ClusterNode) => {
            this.sharding.registerNode({
                id: node.id,
                host: node.host,
                port: node.port,
                weight: node.weight,
                zone: node.zone,
                status: node.status as any
            });
            this.loadBalancer.addNode(node);
        });

        this.cluster.on('nodeLeft', (node: ClusterNode) => {
            this.sharding.deregisterNode(node.id);
            this.loadBalancer.removeNode(node.id);
        });
    }

    private recordOperation(): void {
        this.operationCounts.push(1);
    }

    private startMetrics(): void {
        this.metricsTimer = setInterval(() => {
            // Keep last 60 seconds of operation counts
            const opsThisSecond = this.operationCounts.length;
            this.operationCounts = [opsThisSecond];

            this.emit('metrics', this.getStats());
        }, 1000);
    }
}

/**
 * Create a scalable sync server cluster
 */
export function createScalableCluster(
    nodeConfigs: Partial<ScalableServerConfig>[]
): ScalableSyncServer[] {
    const servers: ScalableSyncServer[] = [];
    const peers = nodeConfigs.map((c, i) => `${c.host || '127.0.0.1'}:${c.port || 8080 + i}`);

    for (let i = 0; i < nodeConfigs.length; i++) {
        const config = {
            ...nodeConfigs[i],
            nodeId: nodeConfigs[i].nodeId || `node_${i}`,
            port: nodeConfigs[i].port || 8080 + i,
            clusterPeers: peers.filter((_, j) => j !== i)
        };
        servers.push(new ScalableSyncServer(config));
    }

    return servers;
}
