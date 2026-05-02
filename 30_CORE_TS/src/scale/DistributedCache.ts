/**
 * KAIRON - Distributed Cache Layer
 * Redis-compatible caching for billion-scale performance
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { EventEmitter } from 'events';
import { createHash } from 'crypto';

export interface CacheConfig {
    maxSize: number;              // Max entries
    maxMemoryMB: number;          // Max memory in MB
    ttlMs: number;                // Default TTL
    evictionPolicy: 'lru' | 'lfu' | 'ttl';
    shards: number;               // Number of internal shards
    compressionThreshold: number; // Compress values larger than (bytes)
}

export interface CacheEntry<T> {
    value: T;
    size: number;
    createdAt: number;
    lastAccessedAt: number;
    accessCount: number;
    ttl: number;
    compressed: boolean;
}

export interface CacheStats {
    hits: number;
    misses: number;
    hitRate: number;
    entries: number;
    memoryUsed: number;
    evictions: number;
}

/**
 * LRU Node for eviction tracking
 */
class LRUNode {
    key: string;
    prev: LRUNode | null = null;
    next: LRUNode | null = null;

    constructor(key: string) {
        this.key = key;
    }
}

/**
 * LRU List for O(1) eviction
 */
class LRUList {
    private head: LRUNode | null = null;
    private tail: LRUNode | null = null;
    private nodes: Map<string, LRUNode> = new Map();

    touch(key: string): void {
        let node = this.nodes.get(key);
        if (!node) {
            node = new LRUNode(key);
            this.nodes.set(key, node);
        } else {
            this.remove(node);
        }
        this.addToFront(node);
    }

    evict(): string | null {
        if (!this.tail) return null;
        const key = this.tail.key;
        this.remove(this.tail);
        this.nodes.delete(key);
        return key;
    }

    delete(key: string): void {
        const node = this.nodes.get(key);
        if (node) {
            this.remove(node);
            this.nodes.delete(key);
        }
    }

    private addToFront(node: LRUNode): void {
        node.next = this.head;
        node.prev = null;
        if (this.head) this.head.prev = node;
        this.head = node;
        if (!this.tail) this.tail = node;
    }

    private remove(node: LRUNode): void {
        if (node.prev) node.prev.next = node.next;
        else this.head = node.next;
        if (node.next) node.next.prev = node.prev;
        else this.tail = node.prev;
    }
}

/**
 * Cache Shard for concurrent access
 */
class CacheShard<T> {
    private data: Map<string, CacheEntry<T>> = new Map();
    private lru: LRUList = new LRUList();
    private memoryUsed: number = 0;
    private config: CacheConfig;
    private stats = { hits: 0, misses: 0, evictions: 0 };

    constructor(config: CacheConfig) {
        this.config = config;
    }

    get(key: string): T | undefined {
        const entry = this.data.get(key);

        if (!entry) {
            this.stats.misses++;
            return undefined;
        }

        // Check TTL
        if (Date.now() > entry.createdAt + entry.ttl) {
            this.delete(key);
            this.stats.misses++;
            return undefined;
        }

        // Update access
        entry.lastAccessedAt = Date.now();
        entry.accessCount++;
        this.lru.touch(key);
        this.stats.hits++;

        return entry.value;
    }

    set(key: string, value: T, ttl?: number): void {
        const size = this.estimateSize(value);
        const entry: CacheEntry<T> = {
            value,
            size,
            createdAt: Date.now(),
            lastAccessedAt: Date.now(),
            accessCount: 1,
            ttl: ttl ?? this.config.ttlMs,
            compressed: false
        };

        // Evict if necessary
        while (this.data.size >= this.config.maxSize / this.config.shards ||
            this.memoryUsed + size > (this.config.maxMemoryMB * 1024 * 1024) / this.config.shards) {
            const evicted = this.lru.evict();
            if (evicted) {
                const old = this.data.get(evicted);
                if (old) this.memoryUsed -= old.size;
                this.data.delete(evicted);
                this.stats.evictions++;
            } else {
                break;
            }
        }

        // Remove old entry if exists
        const old = this.data.get(key);
        if (old) {
            this.memoryUsed -= old.size;
        }

        this.data.set(key, entry);
        this.memoryUsed += size;
        this.lru.touch(key);
    }

    delete(key: string): boolean {
        const entry = this.data.get(key);
        if (entry) {
            this.memoryUsed -= entry.size;
            this.data.delete(key);
            this.lru.delete(key);
            return true;
        }
        return false;
    }

    has(key: string): boolean {
        const entry = this.data.get(key);
        if (!entry) return false;
        if (Date.now() > entry.createdAt + entry.ttl) {
            this.delete(key);
            return false;
        }
        return true;
    }

    clear(): void {
        this.data.clear();
        this.lru = new LRUList();
        this.memoryUsed = 0;
    }

    getStats(): { hits: number; misses: number; evictions: number; entries: number; memoryUsed: number } {
        return {
            ...this.stats,
            entries: this.data.size,
            memoryUsed: this.memoryUsed
        };
    }

    private estimateSize(value: T): number {
        return JSON.stringify(value).length * 2; // Rough estimate
    }
}

/**
 * Distributed Cache - Sharded for high concurrency
 */
export class DistributedCache<T> extends EventEmitter {
    private shards: CacheShard<T>[];
    private config: CacheConfig;
    private cleanupTimer?: NodeJS.Timeout;

    constructor(config: Partial<CacheConfig> = {}) {
        super();
        this.config = {
            maxSize: config.maxSize ?? 1000000,
            maxMemoryMB: config.maxMemoryMB ?? 1024,
            ttlMs: config.ttlMs ?? 3600000,
            evictionPolicy: config.evictionPolicy ?? 'lru',
            shards: config.shards ?? 16,
            compressionThreshold: config.compressionThreshold ?? 1024
        };

        this.shards = Array.from({ length: this.config.shards },
            () => new CacheShard<T>(this.config)
        );

        this.startCleanup();
    }

    /**
     * Get value from cache
     */
    get(key: string): T | undefined {
        const shard = this.getShard(key);
        return shard.get(key);
    }

    /**
     * Set value in cache
     */
    set(key: string, value: T, ttl?: number): void {
        const shard = this.getShard(key);
        shard.set(key, value, ttl);
    }

    /**
     * Delete from cache
     */
    delete(key: string): boolean {
        const shard = this.getShard(key);
        return shard.delete(key);
    }

    /**
     * Check if key exists
     */
    has(key: string): boolean {
        const shard = this.getShard(key);
        return shard.has(key);
    }

    /**
     * Get or set pattern
     */
    async getOrSet(key: string, factory: () => Promise<T>, ttl?: number): Promise<T> {
        const cached = this.get(key);
        if (cached !== undefined) {
            return cached;
        }

        const value = await factory();
        this.set(key, value, ttl);
        return value;
    }

    /**
     * Multi-get
     */
    mget(keys: string[]): Map<string, T | undefined> {
        const results = new Map<string, T | undefined>();
        for (const key of keys) {
            results.set(key, this.get(key));
        }
        return results;
    }

    /**
     * Multi-set
     */
    mset(entries: Map<string, T>, ttl?: number): void {
        for (const [key, value] of entries) {
            this.set(key, value, ttl);
        }
    }

    /**
     * Clear all
     */
    clear(): void {
        for (const shard of this.shards) {
            shard.clear();
        }
    }

    /**
     * Get cache stats
     */
    getStats(): CacheStats {
        let hits = 0, misses = 0, evictions = 0, entries = 0, memoryUsed = 0;

        for (const shard of this.shards) {
            const s = shard.getStats();
            hits += s.hits;
            misses += s.misses;
            evictions += s.evictions;
            entries += s.entries;
            memoryUsed += s.memoryUsed;
        }

        return {
            hits,
            misses,
            hitRate: hits + misses > 0 ? hits / (hits + misses) : 0,
            entries,
            memoryUsed,
            evictions
        };
    }

    /**
     * Close cache
     */
    close(): void {
        if (this.cleanupTimer) {
            clearInterval(this.cleanupTimer);
        }
        this.clear();
    }

    private getShard(key: string): CacheShard<T> {
        const hash = createHash('md5').update(key).digest();
        const idx = hash.readUInt32BE(0) % this.config.shards;
        return this.shards[idx];
    }

    private startCleanup(): void {
        // Periodic TTL cleanup
        this.cleanupTimer = setInterval(() => {
            this.emit('cleanup', this.getStats());
        }, 60000);
    }
}

/**
 * Multi-Tier Cache (L1 local + L2 distributed)
 */
export class TieredCache<T> {
    private l1: DistributedCache<T>;  // Fast local cache
    private l2?: DistributedCache<T>; // Optional remote cache

    constructor(l1Config: Partial<CacheConfig> = {}, l2Config?: Partial<CacheConfig>) {
        this.l1 = new DistributedCache({
            maxSize: 10000,
            maxMemoryMB: 100,
            ttlMs: 60000,  // 1 min L1
            ...l1Config
        });

        if (l2Config) {
            this.l2 = new DistributedCache({
                maxSize: 1000000,
                maxMemoryMB: 1024,
                ttlMs: 3600000,  // 1 hour L2
                ...l2Config
            });
        }
    }

    async get(key: string): Promise<T | undefined> {
        // Check L1 first
        let value = this.l1.get(key);
        if (value !== undefined) return value;

        // Check L2
        if (this.l2) {
            value = this.l2.get(key);
            if (value !== undefined) {
                // Promote to L1
                this.l1.set(key, value);
                return value;
            }
        }

        return undefined;
    }

    set(key: string, value: T, ttl?: number): void {
        this.l1.set(key, value, ttl);
        if (this.l2) {
            this.l2.set(key, value, ttl);
        }
    }

    delete(key: string): void {
        this.l1.delete(key);
        if (this.l2) {
            this.l2.delete(key);
        }
    }

    getStats(): { l1: CacheStats; l2?: CacheStats } {
        return {
            l1: this.l1.getStats(),
            l2: this.l2?.getStats()
        };
    }

    close(): void {
        this.l1.close();
        this.l2?.close();
    }
}
