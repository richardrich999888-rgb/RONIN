/**
 * KAIRON - Causal Runtime
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * The runtime implements:
 * - Operation Log: Append-only causal history
 * - State Store: Algebraic state from log replay
 * - Offline Queue: Operations created while disconnected
 * - KaironNode: Main entry point with CRUD + sync
 * - InMemoryPeer: Testing multi-node scenarios
 */

import { Value, Expression, CausalContext, HLC, Identity, V, E, createHLC, mergeHLC, compareHLC, hashValue, createContext, State, CausalOperation as TypesCausalOperation, TimeProvider, SystemTimeProvider, HistoryProvider } from './types';
import { Evaluator, EvalResult, EvalError } from './evaluator';

export { Value, HLC, State } from './types';

// ═══════════════════════════════════════════════════════════════════════════════
// CAUSAL OPERATION
// ═══════════════════════════════════════════════════════════════════════════════

export interface CausalOperation {
    id: string;
    type: OperationType;
    key: string;
    payload: Value;
    clock: HLC;
    identity: string;
    deps: string[];
    hash: string;
}

export type OperationType = 'set' | 'delete' | 'merge' | 'compute';

// ═══════════════════════════════════════════════════════════════════════════════
// OPERATION LOG - Append-only causal history
// ═══════════════════════════════════════════════════════════════════════════════

export class OperationLog {
    private operations: Map<string, CausalOperation> = new Map();
    private byKey: Map<string, string[]> = new Map();
    private clock: HLC;
    private nodeId: string;
    private maxOperations: number = 10000; // Prevent unbounded growth
    private timeProvider: TimeProvider;

    constructor(nodeId: string, maxOperations: number = 10000, timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.nodeId = nodeId;
        this.timeProvider = timeProvider;
        this.clock = createHLC(nodeId, undefined, this.timeProvider);
        this.maxOperations = maxOperations;
    }

    async append(op: Omit<CausalOperation, 'id' | 'clock' | 'hash'>): Promise<CausalOperation> {
        this.clock = createHLC(this.nodeId, this.clock, this.timeProvider);
        const fullOp: CausalOperation = {
            ...op,
            id: `${this.nodeId}-${this.clock.wallTime}-${this.clock.logical}`,
            clock: this.clock,
            hash: await hashValue(V.map({ type: V.scalar(op.type), key: V.scalar(op.key), payload: op.payload }))
        };
        this.operations.set(fullOp.id, fullOp);
        const keyOps = this.byKey.get(op.key) ?? [];
        keyOps.push(fullOp.id);
        this.byKey.set(op.key, keyOps);
        return fullOp;
    }

    getOperations(key: string): CausalOperation[] {
        return (this.byKey.get(key) ?? []).map(id => this.operations.get(id)!).sort((a, b) => compareHLC(a.clock, b.clock));
    }

    getSince(clock: HLC): CausalOperation[];
    getSince(index: number): CausalOperation[];
    getSince(sinceParam: HLC | number): CausalOperation[] {
        // Support both HLC and index-based queries for backwards compatibility
        if (typeof sinceParam === 'number') {
            // Index-based: return operations from index onwards
            const allOps = Array.from(this.operations.values()).sort((a, b) => compareHLC(a.clock, b.clock));
            return allOps.slice(sinceParam);
        } else {
            // HLC-based: return operations after the given clock
            return Array.from(this.operations.values()).filter(op => compareHLC(op.clock, sinceParam) > 0).sort((a, b) => compareHLC(a.clock, b.clock));
        }
    }

    async merge(remoteOps: CausalOperation[]): Promise<CausalOperation[]> {
        const newOps: CausalOperation[] = [];
        for (const op of remoteOps) {
            if (this.operations.has(op.id)) continue;

            const localClock = this.clock;
            this.clock = mergeHLC(localClock, op.clock, this.nodeId, this.timeProvider);

            this.operations.set(op.id, op);
            const keyOps = this.byKey.get(op.key) ?? [];
            keyOps.push(op.id);
            this.byKey.set(op.key, keyOps);
            newOps.push(op);
        }
        return newOps;
    }

    getClock(): HLC { return this.clock; }
    size(): number { return this.operations.size; }

    /**
     * Check if compaction is needed
     */
    needsCompaction(): boolean {
        return this.operations.size > this.maxOperations;
    }

    /**
     * Get oldest operation timestamp
     */
    getOldestOperationTime(): number {
        if (this.operations.size === 0) return 0;
        let oldest = Infinity;
        for (const op of this.operations.values()) {
            if (op.clock.wallTime < oldest) {
                oldest = op.clock.wallTime;
            }
        }
        return oldest === Infinity ? 0 : oldest;
    }

    /**
     * Compact operations (remove old ones, keep recent)
     */
    compact(keepSince: HLC): number {
        const before = this.operations.size;
        const toRemove: string[] = [];

        for (const [id, op] of this.operations.entries()) {
            if (compareHLC(op.clock, keepSince) <= 0) {
                toRemove.push(id);
            }
        }

        for (const id of toRemove) {
            const op = this.operations.get(id);
            if (op) {
                this.operations.delete(id);
                const keyOps = this.byKey.get(op.key);
                if (keyOps) {
                    const index = keyOps.indexOf(id);
                    if (index > -1) {
                        keyOps.splice(index, 1);
                        if (keyOps.length === 0) {
                            this.byKey.delete(op.key);
                        }
                    }
                }
            }
        }

        return before - this.operations.size;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// STATE STORE - Computes state from operation log
// ═══════════════════════════════════════════════════════════════════════════════

import { SecurityManager, User } from './security/SecurityManager';
import { LicenseEnforcer } from './licensing/LicenseEnforcer';

export type MergeFunction = (a: Value, b: Value, clockA: HLC, clockB: HLC) => Value;
export interface SyncResult { applied: number; clock: HLC; }

export class StateStore implements HistoryProvider {
    private log: OperationLog;
    private cache: Map<string, { value: Value; clock: HLC }> = new Map();
    private mergeStrategies: Map<string, MergeFunction> = new Map();
    private securityManager?: SecurityManager;
    private timeProvider: TimeProvider;

    constructor(nodeId: string, storage?: any, securityManager?: SecurityManager, timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.timeProvider = timeProvider;
        this.log = new OperationLog(nodeId, 10000, this.timeProvider);
        this.securityManager = securityManager;
        if (storage) (this as any).storage = storage;

        // Default strategies
        this.mergeStrategies.set('lww', (a, b, cA, cB) => compareHLC(cA, cB) > 0 ? a : b);
        this.mergeStrategies.set('counter', (a, b) => V.scalar((a.type === 'scalar' && typeof a.value === 'number' ? a.value : 0) + (b.type === 'scalar' && typeof b.value === 'number' ? b.value : 0)));
        this.mergeStrategies.set('max', (a, b) => V.scalar(Math.max(a.type === 'scalar' && typeof a.value === 'number' ? a.value : -Infinity, b.type === 'scalar' && typeof b.value === 'number' ? b.value : -Infinity)));
        this.mergeStrategies.set('set', (a, b) => {
            const setA = a.type === 'list' ? a.elements : [a];
            const setB = b.type === 'list' ? b.elements : [b];
            const combined = [...setA];
            for (const item of setB) if (!combined.some(e => JSON.stringify(e) === JSON.stringify(item))) combined.push(item);
            return V.list(combined);
        });
    }

    private async verifyIdentity(identity: string, action: string, resource: string): Promise<User> {
        if (!this.securityManager) {
            // If No security manager, we might be in testing or legacy mode, but for Zero Trust we should eventually require it.
            // For now, return a dummy user if not present, but log it.
            return { id: identity, roles: ['admin'] };
        }

        const user = await this.securityManager.authenticate(identity);
        const authorized = await this.securityManager.authorize(user, action, resource);

        if (!authorized) {
            throw new Error(`Unauthorized: User ${user.id} does not have ${action} permission on ${resource}`);
        }

        return user;
    }

    async init(): Promise<void> {
        const storage = (this as any).storage;
        if (!storage) return;

        await storage.init();

        // 1. Load clock
        const savedClock = await storage.getClock();
        if (savedClock) (this.log as any).clock = savedClock;

        // 2. Load operations
        const ops = await storage.getOperationsSince({ wallTime: 0, logical: 0, nodeId: '' });
        await this.log.merge(ops);

        // 3. Rebuild cache from ops (simplified)
        for (const op of ops) {
            await this.get(op.key); // Triggers cache population/merge
        }
    }

    registerMergeStrategy(name: string, fn: MergeFunction) { this.mergeStrategies.set(name, fn); }

    async set(key: string, value: Value, identity: string): Promise<CausalOperation> {
        // Zero Trust verification
        await this.verifyIdentity(identity, 'write', key);

        // Input validation
        if (!key || typeof key !== 'string') {
            throw new Error('Key must be a non-empty string');
        }
        if (key.length > 1000) {
            throw new Error('Key length exceeds maximum (1000 characters)');
        }
        if (key.startsWith('__')) {
            throw new Error("Keys starting with '__' are reserved for internal use");
        }

        const op = await this.log.append({ type: 'set', key, payload: value, identity, deps: [] });
        this.cache.set(key, { value, clock: op.clock });

        const storage = (this as any).storage;
        if (storage) {
            await storage.appendOperation(op);
            await storage.setClock(op.clock);
        }

        return op;
    }

    get(key: string): Value | undefined {
        // Input validation
        if (!key || typeof key !== 'string') {
            return undefined;
        }

        const cached = this.cache.get(key);
        if (cached) return cached.value;

        const ops = this.log.getOperations(key);
        if (ops.length === 0) return undefined;

        let value: Value = ops[0].payload;
        let clock = ops[0].clock;
        let deleted = false;

        for (let i = 1; i < ops.length; i++) {
            const op = ops[i];
            if (op.type === 'set') {
                value = op.payload;
                deleted = false;
            } else if (op.type === 'delete') {
                deleted = true;
                // Continue to check if value is set again after delete
            } else if (op.type === 'merge') {
                if (!deleted) {
                    const mergeFn = this.mergeStrategies.get('lww');
                    if (mergeFn) {
                        value = mergeFn(value, op.payload, clock, op.clock);
                    }
                } else {
                    // After delete, treat merge as set
                    value = op.payload;
                    deleted = false;
                }
            }
            clock = op.clock;
        }

        // If last operation was delete, return undefined
        if (deleted) {
            return undefined;
        }

        this.cache.set(key, { value, clock });
        return value;
    }

    async delete(key: string, identity: string): Promise<CausalOperation> {
        // Zero Trust verification
        await this.verifyIdentity(identity, 'delete', key);

        // Input validation
        if (!key || typeof key !== 'string') {
            throw new Error('Key must be a non-empty string');
        }

        const op = await this.log.append({ type: 'delete', key, payload: V.null(), identity, deps: [] });
        // Note: Don't delete from cache immediately - let get() handle it properly
        // This ensures delete operations in the log are respected
        this.cache.delete(key);

        const storage = (this as any).storage;
        if (storage) {
            await storage.appendOperation(op);
            await storage.setClock(op.clock);
        }

        return op;
    }

    async merge(key: string, value: Value, strategy: string, identity: string): Promise<CausalOperation> {
        // Zero Trust verification
        await this.verifyIdentity(identity, 'write', key);

        const current = this.get(key);
        const mergeFn = this.mergeStrategies.get(strategy);
        if (!mergeFn) throw new Error(`Unknown strategy: ${strategy}`);
        const clock = this.log.getClock();
        const merged = current ? mergeFn(current, value, clock, clock) : value;
        return this.set(key, merged, identity);
    }

    async sync(remoteOps: CausalOperation[]): Promise<SyncResult> {
        const newOps = await this.log.merge(remoteOps);
        const storage = (this as any).storage;

        for (const op of newOps) {
            this.cache.delete(op.key);
            if (storage) {
                await storage.appendOperation(op);
            }
        }

        if (storage && newOps.length > 0) {
            await storage.setClock(this.log.getClock());
        }

        return { applied: newOps.length, clock: this.log.getClock() };
    }

    getChanges(since: HLC): CausalOperation[] { return this.log.getSince(since); }
    getClock(): HLC { return this.log.getClock(); }

    query(prefix: string): Map<string, Value> {
        const results = new Map<string, Value>();
        // Iterate over all keys in the log to ensure completeness
        for (const key of (this.log as any).byKey.keys()) {
            if (key.startsWith(prefix)) {
                const value = this.get(key);
                if (value) results.set(key, value);
            }
        }
        return results;
    }

    getAllKeys(): string[] {
        return Array.from((this.log as any).byKey.keys());
    }

    // HistoryProvider Implementation

    async getPreviousValue(key: string, before: HLC): Promise<{ value: Value, clock: HLC } | undefined> {
        // Get all ops strictly before 'before'
        const allOps = this.log.getOperations(key);
        const filteredOps = allOps.filter(op => compareHLC(op.clock, before) < 0);
        return this.computeStateFromOps(key, filteredOps);
    }

    async getValueAt(key: string, at: HLC): Promise<{ value: Value, clock: HLC } | undefined> {
        // Get all ops up to and including 'at'
        const allOps = this.log.getOperations(key);
        const filteredOps = allOps.filter(op => compareHLC(op.clock, at) <= 0);
        return this.computeStateFromOps(key, filteredOps);
    }

    async getHistorySince(key: string, since: HLC): Promise<Array<{ clock: HLC, value: Value }>> {
        const allOps = this.log.getOperations(key);
        return allOps
            .filter(op => compareHLC(op.clock, since) > 0)
            .map(op => ({ clock: op.clock, value: op.payload }));
    }

    private computeStateFromOps(key: string, ops: CausalOperation[]): { value: Value, clock: HLC } | undefined {
        if (ops.length === 0) return undefined;

        let value: Value = ops[0].payload;
        let clock = ops[0].clock;
        let deleted = false;

        for (let i = 1; i < ops.length; i++) {
            const op = ops[i];
            if (op.type === 'set') {
                value = op.payload;
                deleted = false;
            } else if (op.type === 'delete') {
                deleted = true;
            } else if (op.type === 'merge') {
                if (!deleted) {
                    const mergeFn = this.mergeStrategies.get('lww'); // Default to LWW for re-computation if not specified per-key
                    if (mergeFn) {
                        value = mergeFn(value, op.payload, clock, op.clock);
                    }
                } else {
                    value = op.payload;
                    deleted = false;
                }
            }
            clock = op.clock;
        }

        if (deleted) return undefined;
        return { value, clock };
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// OFFLINE QUEUE
// ═══════════════════════════════════════════════════════════════════════════════

export class OfflineQueue {
    private pending: CausalOperation[] = [];
    enqueue(op: CausalOperation): void { this.pending.push(op); }
    getPending(): CausalOperation[] { return [...this.pending]; }
    size(): number { return this.pending.length; }
    clear(): void { this.pending = []; }
}

// ═══════════════════════════════════════════════════════════════════════════════
// KAIRON NODE - Main entry point
// ═══════════════════════════════════════════════════════════════════════════════

export class KaironNode {
    private nodeId: string;
    private store: StateStore;
    private evaluator: Evaluator;
    private offlineQueue: OfflineQueue;
    private identity: Identity;
    private isOnline: boolean = true;
    private peers: Map<string, PeerConnection> = new Map();
    private peerVectors: Map<string, number> = new Map(); // Track last seen op index per peer
    private timeProvider: TimeProvider;

    constructor(nodeId: string, identity: Identity, store?: StateStore, securityManager?: SecurityManager, timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.nodeId = nodeId;
        this.identity = identity;
        this.timeProvider = timeProvider;
        this.store = store ?? new StateStore(nodeId, undefined, securityManager, this.timeProvider);
        this.evaluator = new Evaluator();
        this.offlineQueue = new OfflineQueue();
    }

    async init(licenseKey?: string): Promise<void> {
        // License enforcement
        const key = licenseKey || process.env.KAIRON_LICENSE_KEY;
        if (key) {
            const result = await LicenseEnforcer.getInstance().validateLicense(key);
            if (!result.valid) {
                throw new Error(`License Validation Failed: ${result.message}`);
            }
            console.log(`[License] ${result.message}`);
        } else {
            // For now, allow trial mode if no key, but in production this might be stricter
            console.warn('[License] No license key found. Running in community mode.');
        }

        await this.store.init();
    }

    getNodeId(): string { return this.nodeId; }

    async set(key: string, value: Value, token?: string): Promise<CausalOperation> {
        // In Zero Trust, we might use a token for the actual operation
        const identityId = token || this.identity.id;
        const op = await this.store.set(key, value, identityId);
        if (!this.isOnline) this.offlineQueue.enqueue(op);
        else for (const peer of this.peers.values()) await peer.sync([op]).catch(() => { });
        return op;
    }

    get(key: string): Value | undefined { return this.store.get(key); }

    async delete(key: string, token?: string): Promise<CausalOperation> {
        const identityId = token || this.identity.id;
        const op = await this.store.delete(key, identityId);
        if (!this.isOnline) this.offlineQueue.enqueue(op);
        return op;
    }

    async merge(key: string, value: Value, strategy: string = 'lww', token?: string): Promise<CausalOperation> {
        const identityId = token || this.identity.id;
        const op = await this.store.merge(key, value, strategy, identityId);
        if (!this.isOnline) this.offlineQueue.enqueue(op);
        return op;
    }

    async execute(expr: Expression): Promise<EvalResult> {
        const ctx = createContext(this.nodeId, this.identity);
        ctx.history = this.store;
        return this.evaluator.evaluate(expr, ctx);
    }

    registerMergeStrategy(name: string, fn: MergeFunction): void { this.store.registerMergeStrategy(name, fn); }

    setOnline(online: boolean): void {
        const wasOffline = !this.isOnline;
        this.isOnline = online;
        if (online && wasOffline) {
            const pending = this.offlineQueue.getPending();
            if (pending.length > 0 && this.peers.size > 0) {
                for (const peer of this.peers.values()) peer.sync(pending).catch(() => { });
                this.offlineQueue.clear();
            }
        }
    }

    getOnlineStatus(): boolean { return this.isOnline; }
    getPendingCount(): number { return this.offlineQueue.size(); }

    async connect(peer: PeerConnection): Promise<void> {
        this.peers.set(peer.nodeId, peer);

        // CRITICAL: Calculate what we need to send BEFORE receiving their ops
        // (receiving ops may update our log, which would affect index calculation)
        const lastSentIndex = this.peerVectors.get(peer.nodeId) ?? 0;
        const ourLog = (this.store as any).log;

        // Step 1: Receive ALL operations from peer (INDEX-BASED for reliable transitive sync)
        // We always fetch from index 0 and rely on OperationLog.merge() dedup to skip duplicates
        let theirOps: CausalOperation[];
        if ((peer as any).getAllChanges) {
            // Use index-based retrieval (preferred - handles partitions correctly)
            theirOps = await (peer as any).getAllChanges(0);
        } else {
            // Fallback to HLC-based (for backward compatibility)
            theirOps = await peer.getChanges(this.store.getClock());
        }

        if (theirOps.length > 0) {
            await this.store.sync(theirOps);
        }

        // Step 2: Send our operations to them (INDEX-BASED for transitive sync)
        const ourOps = ourLog.getSince(lastSentIndex);
        if (ourOps.length > 0) {
            await peer.sync(ourOps);
            // Update vector: track how many ops we've sent to this peer
            this.peerVectors.set(peer.nodeId, ourLog.size());
        }
    }

    getClock(): HLC { return this.store.getClock(); }
    getChanges(since: HLC): CausalOperation[] { return this.store.getChanges(since); }
    async receiveOperations(ops: CausalOperation[]): Promise<SyncResult> { return this.store.sync(ops); }
    query(prefix: string): Map<string, Value> { return this.store.query(prefix); }
}

// ═══════════════════════════════════════════════════════════════════════════════
// PEER CONNECTION
// ═══════════════════════════════════════════════════════════════════════════════

export interface PeerConnection {
    nodeId: string;
    getClock(): Promise<HLC>;
    getChanges(since: HLC): Promise<CausalOperation[]>;
    sync(ops: CausalOperation[]): Promise<SyncResult>;
}

export class InMemoryPeer implements PeerConnection {
    nodeId: string;
    private node: KaironNode;
    constructor(node: KaironNode) { this.node = node; this.nodeId = node.getNodeId(); }
    async getClock(): Promise<HLC> { return this.node.getClock(); }
    async getChanges(since: HLC): Promise<CausalOperation[]> { return this.node.getChanges(since); }
    async sync(ops: CausalOperation[]): Promise<SyncResult> { return this.node.receiveOperations(ops); }

    // Index-based retrieval for transitive sync
    async getAllChanges(sinceIndex: number = 0): Promise<CausalOperation[]> {
        const log = (this.node as any).store?.log ?? (this.node as any).store;
        if (log?.getSince) {
            return log.getSince(sinceIndex);
        }
        // Fallback to HLC-based if no index support
        return this.node.getChanges({ wallTime: 0, logical: 0, nodeId: '' });
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// FACTORY FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════════

export function createNode(nodeId: string, options: string | { identityName?: string; store?: StateStore } = {}): KaironNode {
    const identityName = typeof options === 'string' ? options : options.identityName;
    const store = typeof options === 'string' ? undefined : options.store;
    const identity: Identity = { id: `${nodeId}-identity`, publicKey: `pk-${nodeId}`, name: identityName ?? nodeId, claims: new Map() };
    return new KaironNode(nodeId, identity, store);
}

export function createConnectedNodes(count: number): KaironNode[] {
    const nodes: KaironNode[] = [];
    for (let i = 0; i < count; i++) nodes.push(createNode(`node-${i}`));
    for (let i = 0; i < count; i++) for (let j = 0; j < count; j++) if (i !== j) nodes[i].connect(new InMemoryPeer(nodes[j]));
    return nodes;
}
