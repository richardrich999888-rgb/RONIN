/**
 * KAIRON - IndexedDB Storage Adapter
 * Browser-based persistent storage using IndexedDB
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 */

import { HLC, Value, compareHLC } from './types';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface CausalOperation {
    id: string;
    type: 'set' | 'delete' | 'merge' | 'compute';
    key: string;
    payload: Value;
    clock: HLC;
    identity: string;
    deps: string[];
    hash: string;
    room?: string;
}

export interface StorageAdapter {
    init(): Promise<void>;
    close(): Promise<void>;

    // Operations
    appendOperation(op: CausalOperation): Promise<void>;
    getOperations(key: string): Promise<CausalOperation[]>;
    getOperationsSince(clock: HLC): Promise<CausalOperation[]>;
    hasOperation(opId: string): Promise<boolean>;

    // State
    setState(key: string, value: Value, clock: HLC): Promise<void>;
    getState(key: string): Promise<{ value: Value; clock: HLC } | null>;
    deleteState(key: string): Promise<void>;
    queryState(prefix: string): Promise<Map<string, Value>>;
    getAllKeys(): Promise<string[]>;

    // Clock
    getClock(): Promise<HLC | null>;
    setClock(clock: HLC): Promise<void>;

    // Maintenance
    compact?(keepLastN?: number): Promise<number>;
    getStats?(): Promise<{ operationCount: number; stateCount: number }>;
}

// ═══════════════════════════════════════════════════════════════════════════════
// INDEXEDDB STORAGE
// ═══════════════════════════════════════════════════════════════════════════════

const DB_VERSION = 1;
const OPERATIONS_STORE = 'operations';
const STATE_STORE = 'state';
const META_STORE = 'meta';

export class IndexedDBStorage implements StorageAdapter {
    private db: IDBDatabase | null = null;
    private dbName: string;

    constructor(dbName: string = 'kairon') {
        this.dbName = dbName;
    }

    // ─── INITIALIZATION ──────────────────────────────────────────────────────────

    async init(): Promise<void> {
        return new Promise((resolve, reject) => {
            const request = indexedDB.open(this.dbName, DB_VERSION);

            request.onerror = () => reject(new Error(`Failed to open IndexedDB: ${request.error}`));

            request.onsuccess = () => {
                this.db = request.result;
                resolve();
            };

            request.onupgradeneeded = (event: IDBVersionChangeEvent) => {
                const db = (event.target as IDBOpenDBRequest).result;

                // Operations store
                if (!db.objectStoreNames.contains(OPERATIONS_STORE)) {
                    const opsStore = db.createObjectStore(OPERATIONS_STORE, { keyPath: 'id' });
                    opsStore.createIndex('key', 'key', { unique: false });
                    opsStore.createIndex('clock', ['clock.wallTime', 'clock.logical'], { unique: false });
                }

                // State store
                if (!db.objectStoreNames.contains(STATE_STORE)) {
                    db.createObjectStore(STATE_STORE, { keyPath: 'key' });
                }

                // Meta store
                if (!db.objectStoreNames.contains(META_STORE)) {
                    db.createObjectStore(META_STORE, { keyPath: 'key' });
                }
            };
        });
    }

    async close(): Promise<void> {
        if (this.db) {
            this.db.close();
            this.db = null;
        }
    }

    private getDB(): IDBDatabase {
        if (!this.db) throw new Error('Database not initialized');
        return this.db;
    }

    // ─── OPERATIONS ──────────────────────────────────────────────────────────────

    async appendOperation(op: CausalOperation): Promise<void> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(OPERATIONS_STORE, 'readwrite');
            const store = tx.objectStore(OPERATIONS_STORE);
            const request = store.put(op);

            request.onerror = () => reject(request.error);
            request.onsuccess = () => resolve();
        });
    }

    async getOperations(key: string): Promise<CausalOperation[]> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(OPERATIONS_STORE, 'readonly');
            const store = tx.objectStore(OPERATIONS_STORE);
            const index = store.index('key');
            const request = index.getAll(key);

            request.onerror = () => reject(request.error);
            request.onsuccess = () => {
                const ops = request.result as CausalOperation[];
                // Sort by clock
                ops.sort((a, b) => compareHLC(a.clock, b.clock));
                resolve(ops);
            };
        });
    }

    async getOperationsSince(clock: HLC): Promise<CausalOperation[]> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(OPERATIONS_STORE, 'readonly');
            const store = tx.objectStore(OPERATIONS_STORE);
            const request = store.getAll();

            request.onerror = () => reject(request.error);
            request.onsuccess = () => {
                const allOps = request.result as CausalOperation[];
                const filtered = allOps.filter(op => compareHLC(op.clock, clock) > 0);
                filtered.sort((a, b) => compareHLC(a.clock, b.clock));
                resolve(filtered);
            };
        });
    }

    async hasOperation(opId: string): Promise<boolean> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(OPERATIONS_STORE, 'readonly');
            const store = tx.objectStore(OPERATIONS_STORE);
            const request = store.count(opId);

            request.onerror = () => reject(request.error);
            request.onsuccess = () => resolve(request.result > 0);
        });
    }

    // ─── STATE ───────────────────────────────────────────────────────────────────

    async setState(key: string, value: Value, clock: HLC): Promise<void> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(STATE_STORE, 'readwrite');
            const store = tx.objectStore(STATE_STORE);
            const request = store.put({ key, value, clock });

            request.onerror = () => reject(request.error);
            request.onsuccess = () => resolve();
        });
    }

    async getState(key: string): Promise<{ value: Value; clock: HLC } | null> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(STATE_STORE, 'readonly');
            const store = tx.objectStore(STATE_STORE);
            const request = store.get(key);

            request.onerror = () => reject(request.error);
            request.onsuccess = () => {
                if (!request.result) {
                    resolve(null);
                } else {
                    resolve({ value: request.result.value, clock: request.result.clock });
                }
            };
        });
    }

    async deleteState(key: string): Promise<void> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(STATE_STORE, 'readwrite');
            const store = tx.objectStore(STATE_STORE);
            const request = store.delete(key);

            request.onerror = () => reject(request.error);
            request.onsuccess = () => resolve();
        });
    }

    async queryState(prefix: string): Promise<Map<string, Value>> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(STATE_STORE, 'readonly');
            const store = tx.objectStore(STATE_STORE);
            const request = store.getAll();

            request.onerror = () => reject(request.error);
            request.onsuccess = () => {
                const result = new Map<string, Value>();
                for (const item of request.result) {
                    if (item.key.startsWith(prefix)) {
                        result.set(item.key, item.value);
                    }
                }
                resolve(result);
            };
        });
    }

    async getAllKeys(): Promise<string[]> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(STATE_STORE, 'readonly');
            const store = tx.objectStore(STATE_STORE);
            const request = store.getAllKeys();

            request.onerror = () => reject(request.error);
            request.onsuccess = () => resolve(request.result as string[]);
        });
    }

    // ─── CLOCK ───────────────────────────────────────────────────────────────────

    async getClock(): Promise<HLC | null> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(META_STORE, 'readonly');
            const store = tx.objectStore(META_STORE);
            const request = store.get('clock');

            request.onerror = () => reject(request.error);
            request.onsuccess = () => {
                resolve(request.result?.value ?? null);
            };
        });
    }

    async setClock(clock: HLC): Promise<void> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(META_STORE, 'readwrite');
            const store = tx.objectStore(META_STORE);
            const request = store.put({ key: 'clock', value: clock });

            request.onerror = () => reject(request.error);
            request.onsuccess = () => resolve();
        });
    }

    // ─── MAINTENANCE ─────────────────────────────────────────────────────────────

    async compact(keepLastN: number = 1000): Promise<number> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction(OPERATIONS_STORE, 'readwrite');
            const store = tx.objectStore(OPERATIONS_STORE);
            const getAllRequest = store.getAll();

            getAllRequest.onerror = () => reject(getAllRequest.error);
            getAllRequest.onsuccess = () => {
                const allOps = getAllRequest.result as CausalOperation[];

                // Group by key
                const byKey = new Map<string, CausalOperation[]>();
                for (const op of allOps) {
                    const existing = byKey.get(op.key) || [];
                    existing.push(op);
                    byKey.set(op.key, existing);
                }

                // Find operations to delete
                const toDelete: string[] = [];
                for (const [, ops] of byKey) {
                    ops.sort((a, b) => compareHLC(b.clock, a.clock)); // Newest first
                    for (let i = keepLastN; i < ops.length; i++) {
                        toDelete.push(ops[i].id);
                    }
                }

                // Delete old operations
                let deleted = 0;
                const deleteTx = this.getDB().transaction(OPERATIONS_STORE, 'readwrite');
                const deleteStore = deleteTx.objectStore(OPERATIONS_STORE);

                for (const id of toDelete) {
                    const delReq = deleteStore.delete(id);
                    delReq.onsuccess = () => deleted++;
                }

                deleteTx.oncomplete = () => resolve(deleted);
                deleteTx.onerror = () => reject(deleteTx.error);
            };
        });
    }

    async getStats(): Promise<{ operationCount: number; stateCount: number }> {
        return new Promise((resolve, reject) => {
            const tx = this.getDB().transaction([OPERATIONS_STORE, STATE_STORE], 'readonly');

            const opsStore = tx.objectStore(OPERATIONS_STORE);
            const stateStore = tx.objectStore(STATE_STORE);

            const opsCountReq = opsStore.count();
            const stateCountReq = stateStore.count();

            tx.oncomplete = () => {
                resolve({
                    operationCount: opsCountReq.result,
                    stateCount: stateCountReq.result
                });
            };
            tx.onerror = () => reject(tx.error);
        });
    }

    // ─── STATIC HELPERS ──────────────────────────────────────────────────────────

    static async deleteDatabase(dbName: string = 'kairon'): Promise<void> {
        return new Promise((resolve, reject) => {
            const request = indexedDB.deleteDatabase(dbName);
            request.onerror = () => reject(request.error);
            request.onsuccess = () => resolve();
        });
    }

    static isSupported(): boolean {
        return typeof indexedDB !== 'undefined';
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// IN-MEMORY STORAGE (for Node.js / testing)
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * KAIRON - Storage Adapter Interface & Implementations
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */
export class InMemoryStorage implements StorageAdapter {
    private operations: Map<string, CausalOperation> = new Map();
    private state: Map<string, { value: Value; clock: HLC }> = new Map();
    private clock: HLC | null = null;

    async init(): Promise<void> { }
    async close(): Promise<void> {
        this.operations.clear();
        this.state.clear();
        this.clock = null;
    }

    async appendOperation(op: CausalOperation): Promise<void> {
        this.operations.set(op.id, op);
    }

    async getOperations(key: string): Promise<CausalOperation[]> {
        const ops = Array.from(this.operations.values()).filter(op => op.key === key);
        ops.sort((a, b) => compareHLC(a.clock, b.clock));
        return ops;
    }

    async getOperationsSince(clock: HLC): Promise<CausalOperation[]> {
        const ops = Array.from(this.operations.values()).filter(op => compareHLC(op.clock, clock) > 0);
        ops.sort((a, b) => compareHLC(a.clock, b.clock));
        return ops;
    }

    async hasOperation(opId: string): Promise<boolean> {
        return this.operations.has(opId);
    }

    async setState(key: string, value: Value, clock: HLC): Promise<void> {
        this.state.set(key, { value, clock });
    }

    async getState(key: string): Promise<{ value: Value; clock: HLC } | null> {
        return this.state.get(key) ?? null;
    }

    async deleteState(key: string): Promise<void> {
        this.state.delete(key);
    }

    async queryState(prefix: string): Promise<Map<string, Value>> {
        const result = new Map<string, Value>();
        for (const [key, { value }] of this.state) {
            if (key.startsWith(prefix)) {
                result.set(key, value);
            }
        }
        return result;
    }

    async getAllKeys(): Promise<string[]> {
        return Array.from(this.state.keys());
    }

    async getClock(): Promise<HLC | null> {
        return this.clock;
    }

    async setClock(clock: HLC): Promise<void> {
        this.clock = clock;
    }

    async compact(keepLastN: number = 1000): Promise<number> {
        const byKey = new Map<string, CausalOperation[]>();
        for (const op of this.operations.values()) {
            const existing = byKey.get(op.key) || [];
            existing.push(op);
            byKey.set(op.key, existing);
        }

        let deleted = 0;
        for (const [, ops] of byKey) {
            ops.sort((a, b) => compareHLC(b.clock, a.clock));
            for (let i = keepLastN; i < ops.length; i++) {
                this.operations.delete(ops[i].id);
                deleted++;
            }
        }
        return deleted;
    }

    async getStats(): Promise<{ operationCount: number; stateCount: number }> {
        return {
            operationCount: this.operations.size,
            stateCount: this.state.size
        };
    }
}
