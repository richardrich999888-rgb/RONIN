/**
 * KAIRON - Disk Store
 * File-system based persistence (Node.js only)
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import * as fs from 'fs/promises';
import * as path from 'path';
import { HLC, Value } from '../types';
import { CausalOperation } from '../runtime';
import { StorageAdapter } from '../storage';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface DiskStoreConfig {
    dataDir: string;
    syncWrites: boolean;      // fsync after writes
    writeBufferSize: number;  // batch size before flush
}

// ═══════════════════════════════════════════════════════════════════════════════
// DISK STORE
// ═══════════════════════════════════════════════════════════════════════════════

export class DiskStore implements StorageAdapter {
    private config: Required<DiskStoreConfig>;
    private operationsFile: string;
    private stateFile: string;
    private clockFile: string;
    private writeBuffer: CausalOperation[] = [];
    public operationCount: number = 0;
    public stateCount: number = 0;

    constructor(config: Partial<DiskStoreConfig> = {}) {
        this.config = {
            dataDir: config.dataDir ?? './kairon-data',
            syncWrites: config.syncWrites ?? true,
            writeBufferSize: config.writeBufferSize ?? 100
        };

        this.operationsFile = path.join(this.config.dataDir, 'operations.jsonl');
        this.stateFile = path.join(this.config.dataDir, 'state.json');
        this.clockFile = path.join(this.config.dataDir, 'clock.json');
    }

    /**
     * Initialize storage
     */
    async init(): Promise<void> {
        // Create data directory
        await fs.mkdir(this.config.dataDir, { recursive: true });

        // Initialize files if they don't exist
        try {
            await fs.access(this.operationsFile);
        } catch {
            await fs.writeFile(this.operationsFile, '');
        }

        try {
            await fs.access(this.stateFile);
        } catch {
            await fs.writeFile(this.stateFile, JSON.stringify({}));
        }

        try {
            await fs.access(this.clockFile);
        } catch {
            await fs.writeFile(this.clockFile, JSON.stringify({ wallTime: 0, logical: 0, nodeId: '' }));
        }

        // Load counts
        await this.loadCounts();
    }

    /**
     * Close storage
     */
    async close(): Promise<void> {
        // Flush write buffer
        if (this.writeBuffer.length > 0) {
            await this.flushWriteBuffer();
        }
    }

    /**
     * Append operation
     */
    async appendOperation(op: CausalOperation): Promise<void> {
        this.writeBuffer.push(op);
        this.operationCount++;

        if (this.writeBuffer.length >= this.config.writeBufferSize) {
            await this.flushWriteBuffer();
        }
    }

    /**
     * Get operations for key
     */
    async getOperations(key: string): Promise<CausalOperation[]> {
        const allOps = await this.loadAllOperations();
        return allOps.filter(op => op.key === key);
    }

    /**
     * Get operations since clock
     */
    async getOperationsSince(clock: HLC): Promise<CausalOperation[]> {
        const allOps = await this.loadAllOperations();
        return allOps.filter(op =>
            op.clock.wallTime > clock.wallTime ||
            (op.clock.wallTime === clock.wallTime && op.clock.logical > clock.logical)
        );
    }

    /**
     * Check if operation exists
     */
    async hasOperation(opId: string): Promise<boolean> {
        const allOps = await this.loadAllOperations();
        return allOps.some(op => op.id === opId);
    }

    /**
     * Set state
     */
    async setState(key: string, value: Value, clock: HLC): Promise<void> {
        const state = await this.loadState();
        state[key] = { value, clock };
        await this.saveState(state);
        this.stateCount = Object.keys(state).length;
    }

    /**
     * Get state
     */
    async getState(key: string): Promise<{ value: Value; clock: HLC } | null> {
        const state = await this.loadState();
        return state[key] || null;
    }

    /**
     * Delete state
     */
    async deleteState(key: string): Promise<void> {
        const state = await this.loadState();
        delete state[key];
        await this.saveState(state);
        this.stateCount = Object.keys(state).length;
    }

    /**
     * Query state by prefix
     */
    async queryState(prefix: string): Promise<Map<string, Value>> {
        const state = await this.loadState();
        const results = new Map<string, Value>();

        for (const [key, entry] of Object.entries(state)) {
            if (key.startsWith(prefix)) {
                results.set(key, entry.value);
            }
        }

        return results;
    }

    /**
     * Get all keys
     */
    async getAllKeys(): Promise<string[]> {
        const state = await this.loadState();
        return Object.keys(state);
    }

    /**
     * Get clock
     */
    async getClock(): Promise<HLC | null> {
        try {
            const data = await fs.readFile(this.clockFile, 'utf-8');
            return JSON.parse(data);
        } catch {
            return null;
        }
    }

    /**
     * Set clock
     */
    async setClock(clock: HLC): Promise<void> {
        await fs.writeFile(this.clockFile, JSON.stringify(clock));
        if (this.config.syncWrites) {
            const handle = await fs.open(this.clockFile, 'r+');
            await handle.sync();
            await handle.close();
        }
    }

    /**
     * Compact storage
     */
    async compact(keepLastN: number = 1000): Promise<number> {
        const allOps = await this.loadAllOperations();

        // Keep only last N operations
        const toKeep = allOps.slice(-keepLastN);
        const removed = allOps.length - toKeep.length;

        // Rewrite operations file
        await fs.writeFile(this.operationsFile, '');
        for (const op of toKeep) {
            await fs.appendFile(this.operationsFile, JSON.stringify(op) + '\n');
        }

        if (this.config.syncWrites) {
            const handle = await fs.open(this.operationsFile, 'r+');
            await handle.sync();
            await handle.close();
        }

        this.operationCount = toKeep.length;
        return removed;
    }

    /**
     * Get statistics
     */
    async getStats(): Promise<{ operationCount: number; stateCount: number }> {
        return {
            operationCount: this.operationCount,
            stateCount: this.stateCount
        };
    }

    /**
     * Flush write buffer
     */
    private async flushWriteBuffer(): Promise<void> {
        if (this.writeBuffer.length === 0) {
            return;
        }

        const toWrite = this.writeBuffer.splice(0);
        const lines = toWrite.map(op => JSON.stringify(op)).join('\n') + '\n';

        await fs.appendFile(this.operationsFile, lines);

        if (this.config.syncWrites) {
            const handle = await fs.open(this.operationsFile, 'r+');
            await handle.sync();
            await handle.close();
        }
    }

    /**
     * Load all operations
     */
    private async loadAllOperations(): Promise<CausalOperation[]> {
        // Flush buffer first
        if (this.writeBuffer.length > 0) {
            await this.flushWriteBuffer();
        }

        try {
            const data = await fs.readFile(this.operationsFile, 'utf-8');
            const lines = data.split('\n').filter(line => line.trim());
            const ops: CausalOperation[] = [];

            for (const line of lines) {
                try {
                    ops.push(JSON.parse(line));
                } catch (e) {
                    console.warn(`[DiskStore] Skipping corrupted log line: ${line.substring(0, 50)}...`);
                }
            }
            return ops;
        } catch {
            return [];
        }
    }

    /**
     * Load state
     */
    private async loadState(): Promise<Record<string, { value: Value; clock: HLC }>> {
        try {
            const data = await fs.readFile(this.stateFile, 'utf-8');
            return JSON.parse(data);
        } catch {
            return {};
        }
    }

    /**
     * Save state
     */
    private async saveState(state: Record<string, { value: Value; clock: HLC }>): Promise<void> {
        await fs.writeFile(this.stateFile, JSON.stringify(state, null, 2));

        if (this.config.syncWrites) {
            const handle = await fs.open(this.stateFile, 'r+');
            await handle.sync();
            await handle.close();
        }
    }

    /**
     * Load counts
     */
    private async loadCounts(): Promise<void> {
        const allOps = await this.loadAllOperations();
        this.operationCount = allOps.length;

        const state = await this.loadState();
        this.stateCount = Object.keys(state).length;
    }
}
