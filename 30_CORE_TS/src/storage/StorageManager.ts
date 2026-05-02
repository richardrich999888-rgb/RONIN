/**
 * KAIRON - Storage Manager
 * Multi-backend storage abstraction
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HLC, Value } from '../types';
import { StorageAdapter, IndexedDBStorage, InMemoryStorage } from '../storage';
import { SnapshotStore, Snapshot } from './snapshot_store';
import { LogStore } from './log_store';

// ═══════════════════════════════════════════════════════════════════════════════
// STORAGE MANAGER
// ═══════════════════════════════════════════════════════════════════════════════

export interface StorageConfig {
    backend: 'sqlite' | 'indexeddb' | 'memory' | 's3';
    [key: string]: any;
}

export class StorageManager {
    private adapter: StorageAdapter;
    private snapshotStore: SnapshotStore;
    private logStore: LogStore;

    constructor(adapter: StorageAdapter) {
        this.adapter = adapter;
        this.snapshotStore = new SnapshotStore();
        this.logStore = new LogStore();
    }

    /**
     * Create a storage adapter based on backend type
     */
    static async create(config: StorageConfig): Promise<StorageManager> {
        let adapter: StorageAdapter;

        switch (config.backend) {
            case 'indexeddb':
                if (!IndexedDBStorage.isSupported()) {
                    throw new Error('IndexedDB is not supported in this environment');
                }
                adapter = new IndexedDBStorage(config.dbName || 'kairon');
                break;

            case 'memory':
                adapter = new InMemoryStorage();
                break;

            case 'sqlite':
                // SQLite adapter would be Node.js specific
                throw new Error('SQLite storage is not yet implemented in TypeScript core. Use Python SDK or IndexedDB.');

            case 's3':
                throw new Error('S3 storage is not yet implemented');

            default:
                throw new Error(`Unknown storage backend: ${config.backend}`);
        }

        const manager = new StorageManager(adapter);
        await manager.init();
        return manager;
    }

    /**
     * Initialize storage
     */
    async init(): Promise<void> {
        return this.adapter.init();
    }

    /**
     * Close storage
     */
    async close(): Promise<void> {
        return this.adapter.close();
    }

    /**
     * Get the underlying adapter (for advanced use)
     */
    getAdapter(): StorageAdapter {
        return this.adapter;
    }

    /**
     * Sync operations to another storage backend
     */
    async syncToRemote(remoteStorage: StorageAdapter): Promise<number> {
        const clock = await this.adapter.getClock();
        if (!clock) return 0;

        const ops = await this.adapter.getOperationsSince(clock);

        for (const op of ops) {
            await remoteStorage.appendOperation(op);
        }

        return ops.length;
    }

    /**
     * Compact storage (if supported)
     */
    async compact(keepLastN: number = 1000): Promise<number> {
        if (this.adapter.compact) {
            return this.adapter.compact(keepLastN);
        }
        return 0;
    }

    /**
     * Get storage statistics (if supported)
     */
    async getStats(): Promise<{ operationCount: number; stateCount: number } | null> {
        if (this.adapter.getStats) {
            return this.adapter.getStats();
        }
        return null;
    }

    // Delegate all StorageAdapter methods
    async appendOperation(op: any): Promise<void> {
        return this.adapter.appendOperation(op as any);
    }

    async getOperations(key: string): Promise<any[]> {
        return this.adapter.getOperations(key);
    }

    async getOperationsSince(clock: HLC): Promise<any[]> {
        return this.adapter.getOperationsSince(clock);
    }

    async hasOperation(opId: string): Promise<boolean> {
        return this.adapter.hasOperation(opId);
    }

    async setState(key: string, value: Value, clock: HLC): Promise<void> {
        return this.adapter.setState(key, value, clock);
    }

    async getState(key: string): Promise<{ value: Value; clock: HLC } | null> {
        return this.adapter.getState(key);
    }

    async deleteState(key: string): Promise<void> {
        return this.adapter.deleteState(key);
    }

    async queryState(prefix: string): Promise<Map<string, Value>> {
        return this.adapter.queryState(prefix);
    }

    async getAllKeys(): Promise<string[]> {
        return this.adapter.getAllKeys();
    }

    async getClock(): Promise<HLC | null> {
        return this.adapter.getClock();
    }

    async setClock(clock: HLC): Promise<void> {
        return this.adapter.setClock(clock);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // SNAPSHOT & RECOVERY METHODS
    // ═══════════════════════════════════════════════════════════════════════════

    /**
     * Create a snapshot of current state
     */
    async createSnapshot(): Promise<Snapshot> {
        const clock = await this.adapter.getClock();
        if (!clock) {
            throw new Error('Cannot create snapshot: no clock available');
        }

        // Get current state
        const keys = await this.adapter.getAllKeys();
        const state = new Map<string, { value: Value; clock: HLC }>();

        for (const key of keys) {
            const entry = await this.adapter.getState(key);
            if (entry) {
                state.set(key, entry);
            }
        }

        // Get operations
        const operations = await this.adapter.getOperationsSince({ wallTime: 0, logical: 0, nodeId: '' });

        return await this.snapshotStore.createSnapshot(state, operations, clock);
    }

    /**
     * Restore from snapshot
     */
    async restoreFromSnapshot(snapshotId: string): Promise<boolean> {
        const restored = await this.snapshotStore.restoreSnapshot(snapshotId);
        if (!restored) {
            return false;
        }

        // Clear current state
        const keys = await this.adapter.getAllKeys();
        for (const key of keys) {
            await this.adapter.deleteState(key);
        }

        // Restore state
        for (const [key, entry] of restored.state.entries()) {
            await this.adapter.setState(key, entry.value, entry.clock);
        }

        // Restore clock
        await this.adapter.setClock(restored.clock);

        return true;
    }

    /**
     * List available snapshots
     */
    listSnapshots() {
        return this.snapshotStore.listSnapshots();
    }

    /**
     * Get snapshot store
     */
    getSnapshotStore(): SnapshotStore {
        return this.snapshotStore;
    }

    /**
     * Get log store
     */
    getLogStore(): LogStore {
        return this.logStore;
    }

    /**
     * Recover from crash
     */
    async recoverFromCrash(): Promise<{
        recovered: boolean;
        snapshotUsed?: string;
        operationsReplayed: number;
    }> {
        // Try to get latest snapshot
        const latestSnapshot = this.snapshotStore.getLatestSnapshot();
        if (!latestSnapshot) {
            return {
                recovered: false,
                operationsReplayed: 0
            };
        }

        // Restore from snapshot
        const restored = await this.restoreFromSnapshot(latestSnapshot.id);
        if (!restored) {
            return {
                recovered: false,
                operationsReplayed: 0
            };
        }

        // Replay operations since snapshot
        const ops = await this.logStore.getSince(latestSnapshot.clock);
        for (const op of ops) {
            await this.adapter.appendOperation(op as any);
        }

        return {
            recovered: true,
            snapshotUsed: latestSnapshot.id,
            operationsReplayed: ops.length
        };
    }

    /**
     * Enable auto-snapshot
     */
    enableAutoSnapshot(intervalMs: number): void {
        this.snapshotStore.startAutoSnapshot(async () => {
            await this.createSnapshot();
        });
    }

    /**
     * Disable auto-snapshot
     */
    disableAutoSnapshot(): void {
        this.snapshotStore.stopAutoSnapshot();
    }
}

