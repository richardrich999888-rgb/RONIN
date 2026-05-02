/**
 * KAIRON - Connection Pool Manager
 * High-performance connection pooling for 100K+ concurrent connections
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { EventEmitter } from 'events';

export interface PoolConfig {
    minConnections: number;       // Minimum pool size
    maxConnections: number;       // Maximum pool size
    acquireTimeout: number;       // Max wait time (ms)
    idleTimeout: number;          // Close idle after (ms)
    maxLifetime: number;          // Max connection age (ms)
    healthCheckInterval: number;  // Health check frequency (ms)
    queueLimit: number;           // Max pending requests
}

export interface PooledConnection<T> {
    id: string;
    connection: T;
    createdAt: number;
    lastUsedAt: number;
    useCount: number;
    healthy: boolean;
}

export interface PoolStats {
    total: number;
    active: number;
    idle: number;
    pending: number;
    created: number;
    destroyed: number;
    acquireTime: number;        // Avg acquire time (ms)
}

type ConnectionFactory<T> = () => Promise<T>;
type ConnectionValidator<T> = (conn: T) => Promise<boolean>;
type ConnectionDestroyer<T> = (conn: T) => Promise<void>;

/**
 * High-Performance Connection Pool
 * Features:
 * - Lazy connection creation
 * - Health checking
 * - Connection lifecycle management
 * - Queue management for overload
 * - Metrics collection
 */
export class ConnectionPool<T> extends EventEmitter {
    private config: PoolConfig;
    private pool: Map<string, PooledConnection<T>> = new Map();
    private idle: Set<string> = new Set();
    private active: Set<string> = new Set();
    private waitQueue: Array<{
        resolve: (conn: PooledConnection<T>) => void;
        reject: (err: Error) => void;
        startTime: number;
    }> = [];

    private factory: ConnectionFactory<T>;
    private validator: ConnectionValidator<T>;
    private destroyer: ConnectionDestroyer<T>;

    private healthCheckTimer?: NodeJS.Timeout;
    private stats = {
        created: 0,
        destroyed: 0,
        totalAcquireTime: 0,
        acquireCount: 0
    };
    private closed = false;
    private idCounter = 0;

    constructor(
        factory: ConnectionFactory<T>,
        validator: ConnectionValidator<T>,
        destroyer: ConnectionDestroyer<T>,
        config: Partial<PoolConfig> = {}
    ) {
        super();
        this.factory = factory;
        this.validator = validator;
        this.destroyer = destroyer;

        this.config = {
            minConnections: config.minConnections ?? 10,
            maxConnections: config.maxConnections ?? 100,
            acquireTimeout: config.acquireTimeout ?? 30000,
            idleTimeout: config.idleTimeout ?? 600000,
            maxLifetime: config.maxLifetime ?? 3600000,
            healthCheckInterval: config.healthCheckInterval ?? 30000,
            queueLimit: config.queueLimit ?? 10000
        };

        this.startHealthCheck();
    }

    /**
     * Initialize pool with minimum connections
     */
    async initialize(): Promise<void> {
        const promises: Promise<void>[] = [];
        for (let i = 0; i < this.config.minConnections; i++) {
            promises.push(this.createConnection());
        }
        await Promise.all(promises);
        this.emit('initialized', this.getStats());
    }

    /**
     * Acquire a connection from pool
     */
    async acquire(): Promise<PooledConnection<T>> {
        if (this.closed) {
            throw new Error('Pool is closed');
        }

        const startTime = Date.now();

        // Try to get an idle connection
        const idleConn = this.getIdleConnection();
        if (idleConn) {
            this.recordAcquire(startTime);
            return idleConn;
        }

        // Try to create a new connection if under limit
        if (this.pool.size < this.config.maxConnections) {
            await this.createConnection();
            const newConn = this.getIdleConnection();
            if (newConn) {
                this.recordAcquire(startTime);
                return newConn;
            }
        }

        // Queue the request
        if (this.waitQueue.length >= this.config.queueLimit) {
            throw new Error('Connection pool queue limit reached');
        }

        return new Promise((resolve, reject) => {
            const timeoutId = setTimeout(() => {
                const idx = this.waitQueue.findIndex(w => w.resolve === resolve);
                if (idx !== -1) {
                    this.waitQueue.splice(idx, 1);
                }
                reject(new Error('Connection acquire timeout'));
            }, this.config.acquireTimeout);

            this.waitQueue.push({
                resolve: (conn) => {
                    clearTimeout(timeoutId);
                    this.recordAcquire(startTime);
                    resolve(conn);
                },
                reject: (err) => {
                    clearTimeout(timeoutId);
                    reject(err);
                },
                startTime
            });
        });
    }

    /**
     * Release a connection back to pool
     */
    release(conn: PooledConnection<T>): void {
        if (!this.pool.has(conn.id)) return;

        this.active.delete(conn.id);
        conn.lastUsedAt = Date.now();
        conn.useCount++;

        // Check if connection should be destroyed
        if (this.shouldDestroy(conn)) {
            this.destroyConnection(conn.id);
            return;
        }

        // Process wait queue first
        if (this.waitQueue.length > 0) {
            const waiter = this.waitQueue.shift()!;
            this.active.add(conn.id);
            waiter.resolve(conn);
            return;
        }

        // Return to idle pool
        this.idle.add(conn.id);
        this.emit('release', conn.id);
    }

    /**
     * Destroy a specific connection
     */
    async destroy(conn: PooledConnection<T>): Promise<void> {
        await this.destroyConnection(conn.id);
    }

    /**
     * Close the pool
     */
    async close(): Promise<void> {
        this.closed = true;

        if (this.healthCheckTimer) {
            clearInterval(this.healthCheckTimer);
        }

        // Reject all waiting requests
        for (const waiter of this.waitQueue) {
            waiter.reject(new Error('Pool is closing'));
        }
        this.waitQueue = [];

        // Destroy all connections
        const promises = Array.from(this.pool.keys()).map(id =>
            this.destroyConnection(id)
        );
        await Promise.all(promises);

        this.emit('closed');
    }

    /**
     * Get pool statistics
     */
    getStats(): PoolStats {
        return {
            total: this.pool.size,
            active: this.active.size,
            idle: this.idle.size,
            pending: this.waitQueue.length,
            created: this.stats.created,
            destroyed: this.stats.destroyed,
            acquireTime: this.stats.acquireCount > 0
                ? this.stats.totalAcquireTime / this.stats.acquireCount
                : 0
        };
    }

    // Private methods

    private async createConnection(): Promise<void> {
        try {
            const connection = await this.factory();
            const id = `conn_${++this.idCounter}_${Date.now()}`;

            const pooledConn: PooledConnection<T> = {
                id,
                connection,
                createdAt: Date.now(),
                lastUsedAt: Date.now(),
                useCount: 0,
                healthy: true
            };

            this.pool.set(id, pooledConn);
            this.idle.add(id);
            this.stats.created++;
            this.emit('create', id);
        } catch (error) {
            this.emit('createError', error);
        }
    }

    private getIdleConnection(): PooledConnection<T> | null {
        for (const id of this.idle) {
            const conn = this.pool.get(id);
            if (conn && conn.healthy && !this.shouldDestroy(conn)) {
                this.idle.delete(id);
                this.active.add(id);
                return conn;
            }
        }
        return null;
    }

    private async destroyConnection(id: string): Promise<void> {
        const conn = this.pool.get(id);
        if (!conn) return;

        this.pool.delete(id);
        this.idle.delete(id);
        this.active.delete(id);
        this.stats.destroyed++;

        try {
            await this.destroyer(conn.connection);
            this.emit('destroy', id);
        } catch (error) {
            this.emit('destroyError', { id, error });
        }

        // Maintain minimum pool size
        if (!this.closed && this.pool.size < this.config.minConnections) {
            this.createConnection().catch(() => { });
        }
    }

    private shouldDestroy(conn: PooledConnection<T>): boolean {
        const now = Date.now();

        // Max lifetime exceeded
        if (now - conn.createdAt > this.config.maxLifetime) {
            return true;
        }

        // Idle timeout exceeded (only for idle connections)
        if (this.idle.has(conn.id) &&
            now - conn.lastUsedAt > this.config.idleTimeout &&
            this.pool.size > this.config.minConnections) {
            return true;
        }

        return !conn.healthy;
    }

    private startHealthCheck(): void {
        this.healthCheckTimer = setInterval(async () => {
            for (const [id, conn] of this.pool) {
                if (this.idle.has(id)) {
                    try {
                        conn.healthy = await this.validator(conn.connection);
                        if (!conn.healthy) {
                            await this.destroyConnection(id);
                        }
                    } catch {
                        conn.healthy = false;
                        await this.destroyConnection(id);
                    }
                }
            }

            // Clean up old idle connections
            for (const id of this.idle) {
                const conn = this.pool.get(id);
                if (conn && this.shouldDestroy(conn)) {
                    await this.destroyConnection(id);
                }
            }
        }, this.config.healthCheckInterval);
    }

    private recordAcquire(startTime: number): void {
        this.stats.totalAcquireTime += Date.now() - startTime;
        this.stats.acquireCount++;
    }
}

/**
 * Multi-Pool Manager for sharded connections
 */
export class ShardedConnectionPool<T> {
    private pools: Map<string, ConnectionPool<T>> = new Map();
    private factory: ConnectionFactory<T>;
    private validator: ConnectionValidator<T>;
    private destroyer: ConnectionDestroyer<T>;
    private config: Partial<PoolConfig>;

    constructor(
        factory: ConnectionFactory<T>,
        validator: ConnectionValidator<T>,
        destroyer: ConnectionDestroyer<T>,
        config: Partial<PoolConfig> = {}
    ) {
        this.factory = factory;
        this.validator = validator;
        this.destroyer = destroyer;
        this.config = config;
    }

    /**
     * Get or create pool for shard
     */
    async getPool(shardId: string): Promise<ConnectionPool<T>> {
        let pool = this.pools.get(shardId);
        if (!pool) {
            pool = new ConnectionPool(
                this.factory,
                this.validator,
                this.destroyer,
                this.config
            );
            await pool.initialize();
            this.pools.set(shardId, pool);
        }
        return pool;
    }

    /**
     * Acquire connection from shard pool
     */
    async acquire(shardId: string): Promise<PooledConnection<T>> {
        const pool = await this.getPool(shardId);
        return pool.acquire();
    }

    /**
     * Release connection to shard pool
     */
    release(shardId: string, conn: PooledConnection<T>): void {
        const pool = this.pools.get(shardId);
        if (pool) {
            pool.release(conn);
        }
    }

    /**
     * Get aggregate stats
     */
    getStats(): { shards: number; pools: Map<string, PoolStats> } {
        const poolStats = new Map<string, PoolStats>();
        for (const [id, pool] of this.pools) {
            poolStats.set(id, pool.getStats());
        }
        return {
            shards: this.pools.size,
            pools: poolStats
        };
    }

    /**
     * Close all pools
     */
    async close(): Promise<void> {
        const promises = Array.from(this.pools.values()).map(p => p.close());
        await Promise.all(promises);
        this.pools.clear();
    }
}
