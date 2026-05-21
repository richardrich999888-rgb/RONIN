/**
 * KAIRON Platform - Replica Manager
 * Replication with Raft consensus
 */

import { Shard } from '../sharding/shard_manager';

export interface Replica {
    id: string;
    shardId: string;
    nodeId: string;
    role: 'leader' | 'follower' | 'candidate';
    lastLogIndex: number;
    lastLogTerm: number;
    status: 'active' | 'syncing' | 'failed';
}

export interface ReplicationState {
    currentTerm: number;
    votedFor: string | null;
    log: Array<{ term: number; entry: any }>;
    commitIndex: number;
    lastApplied: number;
}

export class ReplicaManager {
    private replicas: Map<string, Replica> = new Map();
    private replicationStates: Map<string, ReplicationState> = new Map();
    private leaders: Map<string, string> = new Map(); // shardId -> replicaId

    /**
     * Create replica for shard
     */
    async createReplica(shardId: string, nodeId: string): Promise<Replica> {
        const id = `replica_${shardId}_${nodeId}_${Date.now()}`;
        
        const replica: Replica = {
            id,
            shardId,
            nodeId,
            role: 'follower',
            lastLogIndex: 0,
            lastLogTerm: 0,
            status: 'active',
        };

        this.replicas.set(id, replica);

        // Initialize replication state
        this.replicationStates.set(id, {
            currentTerm: 0,
            votedFor: null,
            log: [],
            commitIndex: 0,
            lastApplied: 0,
        });

        return replica;
    }

    /**
     * Sync replica
     */
    async syncReplica(replicaId: string): Promise<void> {
        const replica = this.replicas.get(replicaId);
        if (!replica) {
            throw new Error(`Replica ${replicaId} not found`);
        }

        const leaderId = this.leaders.get(replica.shardId);
        if (!leaderId) {
            // No leader, start election
            await this.startElection(replica.shardId);
            return;
        }

        const leader = this.replicas.get(leaderId);
        if (!leader) {
            throw new Error(`Leader ${leaderId} not found`);
        }

        // Sync log entries
        const state = this.replicationStates.get(replicaId)!;
        const leaderState = this.replicationStates.get(leaderId)!;

        if (state.lastLogIndex < leaderState.lastLogIndex) {
            // Need to sync
            replica.status = 'syncing';
            
            // Copy missing entries
            const missingEntries = leaderState.log.slice(state.lastLogIndex);
            state.log.push(...missingEntries);
            state.lastLogIndex = leaderState.lastLogIndex;
            state.lastLogTerm = leaderState.currentTerm;

            replica.status = 'active';
        }
    }

    /**
     * Promote replica to leader
     */
    async promoteReplica(replicaId: string): Promise<void> {
        const replica = this.replicas.get(replicaId);
        if (!replica) {
            throw new Error(`Replica ${replicaId} not found`);
        }

        // Update all replicas for this shard
        const shardReplicas = Array.from(this.replicas.values())
            .filter(r => r.shardId === replica.shardId);

        for (const r of shardReplicas) {
            if (r.id === replicaId) {
                r.role = 'leader';
            } else {
                r.role = 'follower';
            }
        }

        this.leaders.set(replica.shardId, replicaId);
    }

    /**
     * Get replication lag
     */
    getReplicationLag(shardId: string): number {
        const leaderId = this.leaders.get(shardId);
        if (!leaderId) return 0;

        const leader = this.replicas.get(leaderId);
        if (!leader) return 0;

        const replicas = Array.from(this.replicas.values())
            .filter(r => r.shardId === shardId && r.id !== leaderId);

        if (replicas.length === 0) return 0;

        const maxLag = Math.max(
            ...replicas.map(r => leader.lastLogIndex - r.lastLogIndex)
        );

        return maxLag;
    }

    /**
     * Start leader election (Raft)
     */
    private async startElection(shardId: string): Promise<void> {
        const replicas = Array.from(this.replicas.values())
            .filter(r => r.shardId === shardId);

        if (replicas.length === 0) return;

        // Simple election - in production would use full Raft protocol
        const candidate = replicas[0];
        const state = this.replicationStates.get(candidate.id)!;
        
        state.currentTerm++;
        candidate.role = 'candidate';

        // Count votes (simplified)
        let votes = 1; // Vote for self
        for (const replica of replicas.slice(1)) {
            votes++;
        }

        // Become leader if majority
        if (votes > replicas.length / 2) {
            candidate.role = 'leader';
            this.leaders.set(shardId, candidate.id);
        } else {
            candidate.role = 'follower';
        }
    }

    /**
     * Get replica by ID
     */
    getReplica(replicaId: string): Replica | null {
        return this.replicas.get(replicaId) || null;
    }

    /**
     * List replicas for shard
     */
    listReplicas(shardId: string): Replica[] {
        return Array.from(this.replicas.values())
            .filter(r => r.shardId === shardId);
    }
}





















