/**
 * ChronoLattice - Main Entry Point
 * RFC 0001 Reference Implementation
 */

import { ChronoRecorder } from './ChronoRecorder';
import { ChronoReplayer } from './ChronoReplayer';
import { CapsuleRegistry } from './capsules/CapsuleRegistry';
import { TemporalCrypto } from './crypto/TemporalCrypto';
import { FederationManager } from './federation/FederationManager';
import { TranscriptManager } from './federation/TranscriptManager';
import { SignedTranscript, Delta } from './Types';
import { HLC } from '../types.js';
import { ChronoDatabase } from './db/ChronoDatabase';
import { TemporalPolicyEngine, TemporalPrincipal, TemporalCapability } from './policies/TemporalPolicyEngine';
import { TemporalAudit } from './policies/TemporalAudit';
import { TemporalEconomicsEngine } from './economics/TemporalEconomicsEngine';

export class ChronoLattice {
    private recorder: ChronoRecorder;
    private replayer: ChronoReplayer;
    private capsules: CapsuleRegistry;
    private crypto: TemporalCrypto;
    private federation: FederationManager;
    private transcripts: TranscriptManager;
    private db: ChronoDatabase;

    // RFC 0004 Governance
    private policyEngine: TemporalPolicyEngine;
    private audit: TemporalAudit;
    private economics: TemporalEconomicsEngine;
    private currentPrincipal: TemporalPrincipal;

    private state: any;
    private recordingQueue: Promise<any> = Promise.resolve();

    constructor(
        initialState: any = {},
        serviceId: string = 'local',
        principal: TemporalPrincipal = { id: 'root', role: 'admin', capabilities: new Set([TemporalCapability.TEMPORAL_REWIND, TemporalCapability.TEMPORAL_BRANCH]) }
    ) {
        this.state = initialState;
        this.recorder = new ChronoRecorder(this.state);
        this.replayer = new ChronoReplayer(this.recorder, this.state);
        this.capsules = new CapsuleRegistry();
        this.crypto = new TemporalCrypto();
        this.federation = new FederationManager(this.recorder, this.crypto, serviceId);
        this.transcripts = new TranscriptManager(this.recorder, this.crypto);
        this.db = new ChronoDatabase(`./.chronodb-${serviceId}`);

        // Default Policy: Open for now, locked down in prod
        this.policyEngine = new TemporalPolicyEngine({ allow: [], deny: [] });
        this.audit = new TemporalAudit();
        this.economics = new TemporalEconomicsEngine();
        this.currentPrincipal = principal;

        console.log(`[ChronoLattice] Engine initialized for ${serviceId} (RFC 0002+0004+0007)`);
    }

    /**
     * Set the current acting principal (Context switching)
     */
    setPrincipal(principal: TemporalPrincipal) {
        this.currentPrincipal = principal;
        console.log(`[Governance] Switched context to principal: ${principal.id}`);
    }

    /**
     * Initialize the temporal engine (required for PQC keys)
     */
    async init() {
        await this.db.init();
        const metadata = await this.db.loadMetadata();
        if (metadata.currentHead) {
            this.recorder.setHead(metadata.currentHead);
            // In real impl, we should load nodes into recorder memory or use a LRU cache
            const headNode = await this.db.retrieve(metadata.currentHead);
            if (headNode) this.recorder.insertNode(headNode);
        }

        await this.crypto.initialize();
        console.log('[ChronoLattice] Temporal crypto keys generated and state persistence initialized');
    }

    async record(path: string | string[], newValue: any, op: Delta['op'] = 'set', skipPersist: boolean = false) {
        // Enqueue to prevent race conditions
        const recordOperation = async () => {
            const pathArray = Array.isArray(path) ? path : path.split('.');
            const id = await this.recorder.record(op, pathArray, newValue);

            if (!skipPersist) {
                const node = this.recorder.getNode(id);
                if (node) {
                    node.signature = await this.crypto.sign(node.id);
                    await this.db.store(node);

                    const metadata = await this.db.loadMetadata();
                    metadata.currentHead = id;
                    metadata.branches.set(this.recorder.getBranch(), id);
                    await this.db.saveMetadata(metadata);
                }
            }
            return id;
        };

        this.recordingQueue = this.recordingQueue.then(recordOperation);
        return this.recordingQueue;
    }

    /**
     * Persist current state to disk (Useful after batch recording)
     */
    async flush(): Promise<void> {
        const head = this.recorder.getHead();
        if (!head) return;

        const node = this.recorder.getNode(head);
        if (node && !node.signature) {
            node.signature = await this.crypto.sign(node.id);
            await this.db.store(node);

            const metadata = await this.db.loadMetadata();
            metadata.currentHead = head;
            metadata.branches.set(this.recorder.getBranch(), head);
            await this.db.saveMetadata(metadata);
        }
    }

    /**
     * Rewind or Forward state - GOVERNED
     */
    async seek(nodeId: string) {
        const allowed = this.policyEngine.evaluate(this.currentPrincipal, TemporalCapability.TEMPORAL_REWIND, { target: nodeId });

        this.capsules.setReplayMode(true);

        // 1. Audit Check
        await this.audit.log(this.currentPrincipal.id, TemporalCapability.TEMPORAL_REWIND,
            `Seek to ${nodeId} (Hash: ${nodeId.substring(0, 8)})`, allowed ? 'ALLOWED' : 'DENIED');

        if (!allowed) {
            throw new Error(`Access Denied: Principal ${this.currentPrincipal.id} cannot REWIND`);
        }

        // 2. Economics Check
        // Calculate depth (approximate for now)
        const depth = 10; // Placeholder until replayer calculates it
        if (!this.economics.chargeRewind(depth)) {
            throw new Error('Insufficient TCU budget for REWIND');
        }

        await this.replayer.seek(nodeId);
        this.capsules.setReplayMode(false);
    }

    /**
     * Create a new branch - GOVERNED
     */
    async branch(name: string) {
        const allowed = this.policyEngine.evaluate(this.currentPrincipal, TemporalCapability.TEMPORAL_BRANCH, { name });
        await this.audit.log(this.currentPrincipal.id, TemporalCapability.TEMPORAL_BRANCH, `Create branch ${name}`, allowed ? 'ALLOWED' : 'DENIED');

        if (!allowed) throw new Error(`Access Denied: Cannot create branch ${name}`);

        if (!this.economics.chargeBranch(name)) {
            throw new Error('Insufficient TCU budget for BRANCH');
        }

        return this.replayer.branch(name);
    }

    /**
     * Capture nondeterministic time
     */
    now(label: string): number {
        return this.capsules.getTime(label);
    }

    /**
     * Distributed: Link an external node (RFC 0002 Section 6)
     */
    async linkExternal(source: string, nodeId: string, signature: string) {
        return await this.federation.linkExternal(source, nodeId, signature);
    }

    /**
     * Distributed: Export history as a signed transcript (RFC 0002 Section 11)
     */
    async exportTranscript(from: string, to: string) {
        return await this.transcripts.exportTranscript(from, to);
    }

    /**
     * Distributed: Verify a transcript
     */
    async verifyTranscript(transcript: SignedTranscript, publicKey: Uint8Array) {
        return await this.transcripts.verifyTranscript(transcript, publicKey);
    }

    getPublicKey(): Uint8Array {
        return this.crypto.getPublicKey();
    }

    getState() {
        return JSON.parse(JSON.stringify(this.state));
    }

    getHistory() {
        return this.recorder.getNodes().sort((a, b) => a.metadata.timestamp - b.metadata.timestamp);
    }

    getRecorder() { return this.recorder; }

    getClock(): HLC {
        // First principles: If engine is 'local', provide a system-derived HLC
        return {
            wallTime: Date.now(),
            logical: 0,
            nodeId: 'local-node'
        };
    }
}
