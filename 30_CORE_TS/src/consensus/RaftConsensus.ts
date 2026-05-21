/**
 * KAIRON - Raft Consensus Implementation
 * Distributed consensus for leader election and log replication
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { EventEmitter } from 'events';
import { HLC } from '../types';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export enum RaftState {
    FOLLOWER = 'follower',
    CANDIDATE = 'candidate',
    LEADER = 'leader'
}

export interface RaftConfig {
    electionTimeoutMinMs: number;
    electionTimeoutMaxMs: number;
    heartbeatIntervalMs: number;
    maxLogEntriesPerAppend: number;
}

const DEFAULT_CONFIG: RaftConfig = {
    electionTimeoutMinMs: 150,
    electionTimeoutMaxMs: 300,
    heartbeatIntervalMs: 50,
    maxLogEntriesPerAppend: 100
};

export interface LogEntry {
    term: number;
    index: number;
    command: string;
    timestamp: number;
}

export type RaftMessage =
    | RequestVoteMessage
    | RequestVoteResponseMessage
    | AppendEntriesMessage
    | AppendEntriesResponseMessage;

export interface RequestVoteMessage {
    type: 'RequestVote';
    term: number;
    candidateId: string;
    lastLogIndex: number;
    lastLogTerm: number;
}

export interface RequestVoteResponseMessage {
    type: 'RequestVoteResponse';
    term: number;
    voteGranted: boolean;
}

export interface AppendEntriesMessage {
    type: 'AppendEntries';
    term: number;
    leaderId: string;
    prevLogIndex: number;
    prevLogTerm: number;
    entries: LogEntry[];
    leaderCommit: number;
}

export interface AppendEntriesResponseMessage {
    type: 'AppendEntriesResponse';
    term: number;
    success: boolean;
    matchIndex: number;
}

export type TransportFn = (
    peerId: string,
    message: RaftMessage
) => Promise<RaftMessage | null>;

// ═══════════════════════════════════════════════════════════════════════════════
// RAFT NODE
// ═══════════════════════════════════════════════════════════════════════════════

export class RaftNode extends EventEmitter {
    readonly nodeId: string;
    private peers: string[];
    private config: RaftConfig;
    private transportFn: TransportFn;

    // Persistent state
    private currentTerm: number = 0;
    private votedFor: string | null = null;
    private log: LogEntry[] = [];

    // Volatile state
    private commitIndex: number = -1;
    private lastApplied: number = -1;
    private state: RaftState = RaftState.FOLLOWER;
    private leaderId: string | null = null;

    // Leader state
    private nextIndex: Map<string, number> = new Map();
    private matchIndex: Map<string, number> = new Map();

    // Timers
    private electionTimer: ReturnType<typeof setTimeout> | null = null;
    private heartbeatTimer: ReturnType<typeof setInterval> | null = null;
    private running: boolean = false;

    // Votes tracking
    private votesReceived: Set<string> = new Set();

    constructor(
        nodeId: string,
        peers: string[],
        config: Partial<RaftConfig> = {},
        transportFn?: TransportFn
    ) {
        super();
        this.nodeId = nodeId;
        this.peers = peers.filter(p => p !== nodeId);
        this.config = { ...DEFAULT_CONFIG, ...config };
        this.transportFn = transportFn ?? (async () => null);
    }

    // ─── Public API ──────────────────────────────────────────────────────────

    start(): void {
        this.running = true;
        this.state = RaftState.FOLLOWER;
        this.resetElectionTimer();
        this.emit('started', { nodeId: this.nodeId });
    }

    stop(): void {
        this.running = false;
        if (this.electionTimer) {
            clearTimeout(this.electionTimer);
            this.electionTimer = null;
        }
        if (this.heartbeatTimer) {
            clearInterval(this.heartbeatTimer);
            this.heartbeatTimer = null;
        }
        this.emit('stopped', { nodeId: this.nodeId });
    }

    getState(): RaftState {
        return this.state;
    }

    getCurrentTerm(): number {
        return this.currentTerm;
    }

    getLeaderId(): string | null {
        return this.leaderId;
    }

    isLeader(): boolean {
        return this.state === RaftState.LEADER;
    }

    getCommittedEntries(): LogEntry[] {
        return this.log.slice(0, this.commitIndex + 1);
    }

    getLog(): LogEntry[] {
        return [...this.log];
    }

    getCommitIndex(): number {
        return this.commitIndex;
    }

    // ─── Client API ──────────────────────────────────────────────────────────

    async appendEntry(command: string): Promise<boolean> {
        if (this.state !== RaftState.LEADER) {
            return false;
        }

        const entry: LogEntry = {
            term: this.currentTerm,
            index: this.log.length,
            command,
            timestamp: Date.now()
        };
        this.log.push(entry);

        // Replicate to all peers
        const results = await Promise.allSettled(
            this.peers.map(peerId => this.sendAppendEntries(peerId))
        );

        // Count successful replications
        let successCount = 1; // Count self
        for (const result of results) {
            if (result.status === 'fulfilled' && result.value) {
                successCount++;
            }
        }

        // Check if majority replicated
        const majority = Math.floor((this.peers.length + 1) / 2) + 1;
        if (successCount >= majority) {
            this.advanceCommitIndex();
            return true;
        }

        return false;
    }

    // ─── Message Handling ────────────────────────────────────────────────────

    async handleMessage(message: RaftMessage): Promise<RaftMessage | null> {
        if (!this.running) return null;

        switch (message.type) {
            case 'RequestVote':
                return this.handleRequestVote(message);
            case 'RequestVoteResponse':
                this.handleRequestVoteResponse(message);
                return null;
            case 'AppendEntries':
                return this.handleAppendEntries(message);
            case 'AppendEntriesResponse':
                this.handleAppendEntriesResponse(message);
                return null;
            default:
                return null;
        }
    }

    // ─── Election ────────────────────────────────────────────────────────────

    private resetElectionTimer(): void {
        if (this.electionTimer) {
            clearTimeout(this.electionTimer);
        }
        if (!this.running) return;

        const timeout = this.config.electionTimeoutMinMs +
            Math.random() * (this.config.electionTimeoutMaxMs - this.config.electionTimeoutMinMs);

        this.electionTimer = setTimeout(() => {
            if (this.running && this.state !== RaftState.LEADER) {
                this.startElection();
            }
        }, timeout);
    }

    private async startElection(): Promise<void> {
        this.currentTerm++;
        this.state = RaftState.CANDIDATE;
        this.votedFor = this.nodeId;
        this.votesReceived = new Set([this.nodeId]);

        this.emit('electionStarted', {
            nodeId: this.nodeId,
            term: this.currentTerm
        });

        const lastLogIndex = this.log.length - 1;
        const lastLogTerm = lastLogIndex >= 0 ? this.log[lastLogIndex].term : 0;

        const voteRequest: RequestVoteMessage = {
            type: 'RequestVote',
            term: this.currentTerm,
            candidateId: this.nodeId,
            lastLogIndex,
            lastLogTerm
        };

        // Send vote requests to all peers
        const results = await Promise.allSettled(
            this.peers.map(async (peerId) => {
                const response = await this.transportFn(peerId, voteRequest);
                if (response && response.type === 'RequestVoteResponse') {
                    this.handleRequestVoteResponse(response);
                }
            })
        );

        this.resetElectionTimer();
    }

    private handleRequestVote(msg: RequestVoteMessage): RequestVoteResponseMessage {
        // Step down if we see a higher term
        if (msg.term > this.currentTerm) {
            this.stepDown(msg.term);
        }

        let voteGranted = false;

        if (msg.term >= this.currentTerm) {
            const canVote = this.votedFor === null || this.votedFor === msg.candidateId;
            const lastLogIndex = this.log.length - 1;
            const lastLogTerm = lastLogIndex >= 0 ? this.log[lastLogIndex].term : 0;

            // Candidate's log must be at least as up-to-date
            const logIsUpToDate =
                msg.lastLogTerm > lastLogTerm ||
                (msg.lastLogTerm === lastLogTerm && msg.lastLogIndex >= lastLogIndex);

            if (canVote && logIsUpToDate) {
                voteGranted = true;
                this.votedFor = msg.candidateId;
                this.resetElectionTimer();
            }
        }

        return {
            type: 'RequestVoteResponse',
            term: this.currentTerm,
            voteGranted
        };
    }

    private handleRequestVoteResponse(msg: RequestVoteResponseMessage): void {
        if (msg.term > this.currentTerm) {
            this.stepDown(msg.term);
            return;
        }

        if (this.state !== RaftState.CANDIDATE || msg.term !== this.currentTerm) {
            return;
        }

        if (msg.voteGranted) {
            this.votesReceived.add('vote_' + this.votesReceived.size);
            const majority = Math.floor((this.peers.length + 1) / 2) + 1;

            if (this.votesReceived.size >= majority) {
                this.becomeLeader();
            }
        }
    }

    private becomeLeader(): void {
        this.state = RaftState.LEADER;
        this.leaderId = this.nodeId;

        // Initialize leader state
        for (const peer of this.peers) {
            this.nextIndex.set(peer, this.log.length);
            this.matchIndex.set(peer, -1);
        }

        // Start heartbeat
        if (this.heartbeatTimer) {
            clearInterval(this.heartbeatTimer);
        }
        this.heartbeatTimer = setInterval(() => {
            if (this.running && this.state === RaftState.LEADER) {
                this.sendHeartbeats();
            }
        }, this.config.heartbeatIntervalMs);

        // Send initial heartbeat immediately
        this.sendHeartbeats();

        this.emit('leaderElected', {
            nodeId: this.nodeId,
            term: this.currentTerm
        });
    }

    private stepDown(newTerm: number): void {
        this.currentTerm = newTerm;
        this.state = RaftState.FOLLOWER;
        this.votedFor = null;

        if (this.heartbeatTimer) {
            clearInterval(this.heartbeatTimer);
            this.heartbeatTimer = null;
        }

        this.resetElectionTimer();
        this.emit('steppedDown', {
            nodeId: this.nodeId,
            term: newTerm
        });
    }

    // ─── Log Replication ─────────────────────────────────────────────────────

    private async sendHeartbeats(): Promise<void> {
        await Promise.allSettled(
            this.peers.map(peerId => this.sendAppendEntries(peerId))
        );
    }

    private async sendAppendEntries(peerId: string): Promise<boolean> {
        const nextIdx = this.nextIndex.get(peerId) ?? this.log.length;
        const prevLogIndex = nextIdx - 1;
        const prevLogTerm = prevLogIndex >= 0 && prevLogIndex < this.log.length
            ? this.log[prevLogIndex].term
            : 0;

        const entries = this.log.slice(
            nextIdx,
            nextIdx + this.config.maxLogEntriesPerAppend
        );

        const msg: AppendEntriesMessage = {
            type: 'AppendEntries',
            term: this.currentTerm,
            leaderId: this.nodeId,
            prevLogIndex,
            prevLogTerm,
            entries,
            leaderCommit: this.commitIndex
        };

        try {
            const response = await this.transportFn(peerId, msg);
            if (response && response.type === 'AppendEntriesResponse') {
                if (response.term > this.currentTerm) {
                    this.stepDown(response.term);
                    return false;
                }

                if (response.success) {
                    this.nextIndex.set(peerId, nextIdx + entries.length);
                    this.matchIndex.set(peerId, response.matchIndex);
                    this.advanceCommitIndex();
                    return true;
                } else {
                    // Decrement nextIndex and retry
                    this.nextIndex.set(peerId, Math.max(0, nextIdx - 1));
                }
            }
        } catch {
            // Transport failure — will retry on next heartbeat
        }
        return false;
    }

    private handleAppendEntries(msg: AppendEntriesMessage): AppendEntriesResponseMessage {
        // Step down if higher term
        if (msg.term > this.currentTerm) {
            this.stepDown(msg.term);
        }

        // Reject if stale term
        if (msg.term < this.currentTerm) {
            return {
                type: 'AppendEntriesResponse',
                term: this.currentTerm,
                success: false,
                matchIndex: -1
            };
        }

        // Valid leader heartbeat — reset election timer
        this.leaderId = msg.leaderId;
        this.state = RaftState.FOLLOWER;
        this.resetElectionTimer();

        // Check log consistency
        if (msg.prevLogIndex >= 0) {
            if (msg.prevLogIndex >= this.log.length) {
                return {
                    type: 'AppendEntriesResponse',
                    term: this.currentTerm,
                    success: false,
                    matchIndex: this.log.length - 1
                };
            }
            if (this.log[msg.prevLogIndex].term !== msg.prevLogTerm) {
                // Delete conflicting entries
                this.log.splice(msg.prevLogIndex);
                return {
                    type: 'AppendEntriesResponse',
                    term: this.currentTerm,
                    success: false,
                    matchIndex: this.log.length - 1
                };
            }
        }

        // Append new entries
        for (const entry of msg.entries) {
            if (entry.index < this.log.length) {
                if (this.log[entry.index].term !== entry.term) {
                    this.log.splice(entry.index);
                    this.log.push(entry);
                }
            } else {
                this.log.push(entry);
            }
        }

        // Update commit index
        if (msg.leaderCommit > this.commitIndex) {
            this.commitIndex = Math.min(msg.leaderCommit, this.log.length - 1);
            this.applyCommitted();
        }

        return {
            type: 'AppendEntriesResponse',
            term: this.currentTerm,
            success: true,
            matchIndex: this.log.length - 1
        };
    }

    private handleAppendEntriesResponse(msg: AppendEntriesResponseMessage): void {
        if (msg.term > this.currentTerm) {
            this.stepDown(msg.term);
        }
    }

    // ─── Commit Management ───────────────────────────────────────────────────

    private advanceCommitIndex(): void {
        if (this.state !== RaftState.LEADER) return;

        // Find the highest index replicated on a majority
        for (let n = this.log.length - 1; n > this.commitIndex; n--) {
            if (this.log[n].term !== this.currentTerm) continue;

            let replicatedCount = 1; // Count self
            for (const peer of this.peers) {
                const matchIdx = this.matchIndex.get(peer) ?? -1;
                if (matchIdx >= n) {
                    replicatedCount++;
                }
            }

            const majority = Math.floor((this.peers.length + 1) / 2) + 1;
            if (replicatedCount >= majority) {
                this.commitIndex = n;
                this.applyCommitted();
                break;
            }
        }
    }

    private applyCommitted(): void {
        while (this.lastApplied < this.commitIndex) {
            this.lastApplied++;
            const entry = this.log[this.lastApplied];
            this.emit('entryCommitted', {
                entry,
                index: this.lastApplied
            });
        }
    }
}
