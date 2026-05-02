/**
 * KAIRON - Persistence Adapter Interface
 * Pluggable persistence for volatile state components
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

/**
 * Generic persistence adapter interface
 * 
 * Implementations can use:
 * - SQLite (local)
 * - LevelDB (local)
 * - Redis (distributed)
 * - PostgreSQL (production)
 */
export interface PersistenceAdapter {
    /**
     * Initialize the persistence layer
     */
    init(): Promise<void>;

    /**
     * Close the persistence layer
     */
    close(): Promise<void>;

    /**
     * Get a value by key
     */
    get<T>(key: string): Promise<T | null>;

    /**
     * Set a value by key
     */
    set<T>(key: string, value: T, ttl?: number): Promise<void>;

    /**
     * Delete a value by key
     */
    delete(key: string): Promise<void>;

    /**
     * Check if a key exists
     */
    has(key: string): Promise<boolean>;

    /**
     * Get all keys matching a prefix
     */
    keys(prefix: string): Promise<string[]>;

    /**
     * Clear all data (use with caution)
     */
    clear(): Promise<void>;
}

/**
 * Rate limit entry
 */
export interface RateLimitEntry {
    identityId: string;
    timestamps: number[];
    windowMs: number;
    maxOps: number;
}

/**
 * Policy rate limit persistence
 */
export interface PolicyRateLimitStore {
    getRateLimit(identityId: string, windowMs: number): Promise<RateLimitEntry | null>;
    setRateLimit(entry: RateLimitEntry): Promise<void>;
    clearRateLimit(identityId: string): Promise<void>;
    clearExpired(olderThan: number): Promise<number>;
}

/**
 * Intelligence graph persistence
 */
export interface IntelligenceGraphStore {
    saveGraph(graphData: any): Promise<void>;
    loadGraph(): Promise<any | null>;
    saveNode(nodeId: string, nodeData: any): Promise<void>;
    loadNode(nodeId: string): Promise<any | null>;
    deleteNode(nodeId: string): Promise<void>;
}

/**
 * Wallet event persistence
 */
export interface WalletEventStore {
    appendEvent(walletId: string, event: any): Promise<void>;
    getEvents(walletId: string, limit: number): Promise<any[]>;
    getEventsSince(walletId: string, since: number): Promise<any[]>;
    clearOldEvents(walletId: string, olderThan: number): Promise<number>;
}

/**
 * Merkle anchor persistence
 */
export interface MerkleAnchorStore {
    saveAnchor(anchor: any): Promise<void>;
    getLatestAnchor(): Promise<any | null>;
    getAnchorsSince(timestamp: number): Promise<any[]>;
}
