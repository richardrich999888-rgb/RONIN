/**
 * KAIRON - Cluster Coordinator
 * Node discovery, leader election, and cluster management
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { EventEmitter } from 'events';
import { createHash, randomBytes } from 'crypto';

export interface ClusterNode {
    id: string;
    host: string;
    port: number;
    role: 'leader' | 'follower' | 'candidate';
    status: 'active' | 'suspect' | 'dead';
    lastHeartbeat: number;
    metadata: Record<string, any>;
    weight: number;
    zone: string;
}

export interface ClusterConfig {
    nodeId: string;
    host: string;
    port: number;
    zone: string;
    heartbeatInterval: number;     // ms
    heartbeatTimeout: number;      // ms
    electionTimeout: number;       // ms
    gossipInterval: number;        // ms
    maxNodes: number;
}

export interface ClusterState {
    term: number;
    leader: string | null;
    nodes: Map<string, ClusterNode>;
    lastUpdate: number;
}

/**
 * Cluster Coordinator
 * Provides:
 * - Node discovery (gossip protocol)
 * - Leader election (Raft-inspired)
 * - Health monitoring
 * - Cluster state management
 */
export class ClusterCoordinator extends EventEmitter {
    private config: ClusterConfig;
    private state: ClusterState;
    private heartbeatTimer?: NodeJS.Timeout;
    private electionTimer?: NodeJS.Timeout;
    private gossipTimer?: NodeJS.Timeout;
    private votesReceived: Set<string> = new Set();
    private votedFor: string | null = null;

    constructor(config: Partial<ClusterConfig>) {
        super();
        this.config = {
            nodeId: config.nodeId ?? `node_${randomBytes(8).toString('hex')}`,
            host: config.host ?? '127.0.0.1',
            port: config.port ?? 7000,
            zone: config.zone ?? 'default',
            heartbeatInterval: config.heartbeatInterval ?? 1000,
            heartbeatTimeout: config.heartbeatTimeout ?? 5000,
            electionTimeout: config.electionTimeout ?? 3000,
            gossipInterval: config.gossipInterval ?? 2000,
            maxNodes: config.maxNodes ?? 1000
        };

        this.state = {
            term: 0,
            leader: null,
            nodes: new Map(),
            lastUpdate: Date.now()
        };

        // Register self
        this.registerNode({
            id: this.config.nodeId,
            host: this.config.host,
            port: this.config.port,
            role: 'follower',
            status: 'active',
            lastHeartbeat: Date.now(),
            metadata: {},
            weight: 1,
            zone: this.config.zone
        });
    }

    /**
     * Start cluster coordination
     */
    start(): void {
        this.startHeartbeat();
        this.startElectionTimer();
        this.startGossip();
        this.emit('started', { nodeId: this.config.nodeId });
    }

    /**
     * Stop cluster coordination
     */
    stop(): void {
        if (this.heartbeatTimer) clearInterval(this.heartbeatTimer);
        if (this.electionTimer) clearTimeout(this.electionTimer);
        if (this.gossipTimer) clearInterval(this.gossipTimer);
        this.emit('stopped', { nodeId: this.config.nodeId });
    }

    /**
     * Register a node in the cluster
     */
    registerNode(node: ClusterNode): void {
        if (this.state.nodes.size >= this.config.maxNodes) {
            this.emit('error', new Error('Max nodes limit reached'));
            return;
        }

        this.state.nodes.set(node.id, node);
        this.state.lastUpdate = Date.now();
        this.emit('nodeJoined', node);
    }

    /**
     * Remove a node from the cluster
     */
    removeNode(nodeId: string): void {
        const node = this.state.nodes.get(nodeId);
        if (node) {
            this.state.nodes.delete(nodeId);
            this.state.lastUpdate = Date.now();
            this.emit('nodeLeft', node);

            // Trigger election if leader left
            if (this.state.leader === nodeId) {
                this.state.leader = null;
                this.startElection();
            }
        }
    }

    /**
     * Get current leader
     */
    getLeader(): ClusterNode | null {
        if (!this.state.leader) return null;
        return this.state.nodes.get(this.state.leader) || null;
    }

    /**
     * Check if this node is leader
     */
    isLeader(): boolean {
        return this.state.leader === this.config.nodeId;
    }

    /**
     * Get all active nodes
     */
    getActiveNodes(): ClusterNode[] {
        return Array.from(this.state.nodes.values())
            .filter(n => n.status === 'active');
    }

    /**
     * Get nodes by zone
     */
    getNodesByZone(zone: string): ClusterNode[] {
        return this.getActiveNodes().filter(n => n.zone === zone);
    }

    /**
     * Handle heartbeat from another node
     */
    handleHeartbeat(fromNodeId: string, term: number, leaderId: string | null): void {
        const node = this.state.nodes.get(fromNodeId);
        if (node) {
            node.lastHeartbeat = Date.now();
            node.status = 'active';
        }

        // Update term if behind
        if (term > this.state.term) {
            this.state.term = term;
            this.state.leader = leaderId;
            this.stepDown();
        }

        // Accept leader
        if (leaderId && term >= this.state.term) {
            this.state.leader = leaderId;
            this.resetElectionTimer();
        }
    }

    /**
     * Handle vote request
     */
    handleVoteRequest(candidateId: string, term: number): { granted: boolean; term: number } {
        // Reject if our term is higher
        if (term < this.state.term) {
            return { granted: false, term: this.state.term };
        }

        // Update term if behind
        if (term > this.state.term) {
            this.state.term = term;
            this.votedFor = null;
            this.stepDown();
        }

        // Grant vote if haven't voted this term
        if (this.votedFor === null || this.votedFor === candidateId) {
            this.votedFor = candidateId;
            this.resetElectionTimer();
            return { granted: true, term: this.state.term };
        }

        return { granted: false, term: this.state.term };
    }

    /**
     * Handle vote response
     */
    handleVoteResponse(fromNodeId: string, term: number, granted: boolean): void {
        if (term > this.state.term) {
            this.state.term = term;
            this.stepDown();
            return;
        }

        if (granted && this.getSelf()?.role === 'candidate') {
            this.votesReceived.add(fromNodeId);

            // Check if we have majority
            const majority = Math.floor(this.state.nodes.size / 2) + 1;
            if (this.votesReceived.size >= majority) {
                this.becomeLeader();
            }
        }
    }

    /**
     * Get cluster state
     */
    getState(): ClusterState {
        return { ...this.state };
    }

    /**
     * Get cluster stats
     */
    getStats(): {
        nodeCount: number;
        activeNodes: number;
        leader: string | null;
        term: number;
        zones: string[];
    } {
        const activeNodes = this.getActiveNodes();
        const zones = [...new Set(activeNodes.map(n => n.zone))];

        return {
            nodeCount: this.state.nodes.size,
            activeNodes: activeNodes.length,
            leader: this.state.leader,
            term: this.state.term,
            zones
        };
    }

    // Private methods

    private getSelf(): ClusterNode | undefined {
        return this.state.nodes.get(this.config.nodeId);
    }

    private startHeartbeat(): void {
        this.heartbeatTimer = setInterval(() => {
            // Check for dead nodes
            const now = Date.now();
            for (const [id, node] of this.state.nodes) {
                if (id === this.config.nodeId) continue;

                const elapsed = now - node.lastHeartbeat;
                if (elapsed > this.config.heartbeatTimeout) {
                    if (node.status === 'active') {
                        node.status = 'suspect';
                        this.emit('nodeSuspect', node);
                    } else if (node.status === 'suspect' && elapsed > this.config.heartbeatTimeout * 2) {
                        node.status = 'dead';
                        this.emit('nodeDead', node);
                        this.removeNode(id);
                    }
                }
            }

            // Send heartbeat if leader
            if (this.isLeader()) {
                this.emit('sendHeartbeat', {
                    nodeId: this.config.nodeId,
                    term: this.state.term,
                    leaderId: this.config.nodeId
                });
            }
        }, this.config.heartbeatInterval);
    }

    private startElectionTimer(): void {
        this.resetElectionTimer();
    }

    private resetElectionTimer(): void {
        if (this.electionTimer) clearTimeout(this.electionTimer);

        // Randomize timeout to prevent split votes
        const timeout = this.config.electionTimeout +
            Math.random() * this.config.electionTimeout;

        this.electionTimer = setTimeout(() => {
            if (!this.state.leader || this.state.nodes.get(this.state.leader)?.status !== 'active') {
                this.startElection();
            }
        }, timeout);
    }

    private startElection(): void {
        this.state.term++;
        this.votedFor = this.config.nodeId;
        this.votesReceived = new Set([this.config.nodeId]);

        const self = this.getSelf();
        if (self) {
            self.role = 'candidate';
        }

        this.emit('electionStarted', {
            nodeId: this.config.nodeId,
            term: this.state.term
        });

        // Request votes from all nodes
        this.emit('requestVotes', {
            candidateId: this.config.nodeId,
            term: this.state.term
        });

        this.resetElectionTimer();
    }

    private becomeLeader(): void {
        const self = this.getSelf();
        if (self) {
            self.role = 'leader';
        }

        this.state.leader = this.config.nodeId;
        this.emit('leaderElected', {
            nodeId: this.config.nodeId,
            term: this.state.term
        });

        // Stop election timer, start sending heartbeats
        if (this.electionTimer) clearTimeout(this.electionTimer);
    }

    private stepDown(): void {
        const self = this.getSelf();
        if (self) {
            self.role = 'follower';
        }
        this.votedFor = null;
        this.votesReceived.clear();
    }

    private startGossip(): void {
        this.gossipTimer = setInterval(() => {
            // Emit gossip event with current cluster state
            this.emit('gossip', {
                nodeId: this.config.nodeId,
                nodes: Array.from(this.state.nodes.values()),
                term: this.state.term,
                leader: this.state.leader
            });
        }, this.config.gossipInterval);
    }
}

/**
 * Load Balancer - Routes requests to nodes
 */
export class LoadBalancer extends EventEmitter {
    private nodes: Map<string, ClusterNode> = new Map();
    private roundRobinIndex: number = 0;
    private algorithm: 'round_robin' | 'least_connections' | 'weighted' | 'random';
    private connectionCounts: Map<string, number> = new Map();

    constructor(algorithm: 'round_robin' | 'least_connections' | 'weighted' | 'random' = 'weighted') {
        super();
        this.algorithm = algorithm;
    }

    /**
     * Add node to load balancer
     */
    addNode(node: ClusterNode): void {
        this.nodes.set(node.id, node);
        this.connectionCounts.set(node.id, 0);
    }

    /**
     * Remove node from load balancer
     */
    removeNode(nodeId: string): void {
        this.nodes.delete(nodeId);
        this.connectionCounts.delete(nodeId);
    }

    /**
     * Get next node for request
     */
    getNode(): ClusterNode | null {
        const activeNodes = Array.from(this.nodes.values())
            .filter(n => n.status === 'active');

        if (activeNodes.length === 0) return null;

        switch (this.algorithm) {
            case 'round_robin':
                return this.roundRobin(activeNodes);
            case 'least_connections':
                return this.leastConnections(activeNodes);
            case 'weighted':
                return this.weighted(activeNodes);
            case 'random':
                return activeNodes[Math.floor(Math.random() * activeNodes.length)];
            default:
                return activeNodes[0];
        }
    }

    /**
     * Get node with zone affinity
     */
    getNodeWithZone(preferredZone: string): ClusterNode | null {
        const zoneNodes = Array.from(this.nodes.values())
            .filter(n => n.status === 'active' && n.zone === preferredZone);

        if (zoneNodes.length > 0) {
            return this.weighted(zoneNodes);
        }

        return this.getNode();
    }

    /**
     * Record connection start
     */
    recordConnectionStart(nodeId: string): void {
        const count = this.connectionCounts.get(nodeId) || 0;
        this.connectionCounts.set(nodeId, count + 1);
    }

    /**
     * Record connection end
     */
    recordConnectionEnd(nodeId: string): void {
        const count = this.connectionCounts.get(nodeId) || 0;
        this.connectionCounts.set(nodeId, Math.max(0, count - 1));
    }

    /**
     * Get load balancer stats
     */
    getStats(): {
        algorithm: string;
        nodeCount: number;
        connections: Map<string, number>;
    } {
        return {
            algorithm: this.algorithm,
            nodeCount: this.nodes.size,
            connections: new Map(this.connectionCounts)
        };
    }

    private roundRobin(nodes: ClusterNode[]): ClusterNode {
        this.roundRobinIndex = (this.roundRobinIndex + 1) % nodes.length;
        return nodes[this.roundRobinIndex];
    }

    private leastConnections(nodes: ClusterNode[]): ClusterNode {
        let minNode = nodes[0];
        let minConns = this.connectionCounts.get(minNode.id) || 0;

        for (const node of nodes) {
            const conns = this.connectionCounts.get(node.id) || 0;
            if (conns < minConns) {
                minNode = node;
                minConns = conns;
            }
        }

        return minNode;
    }

    private weighted(nodes: ClusterNode[]): ClusterNode {
        const totalWeight = nodes.reduce((sum, n) => sum + n.weight, 0);
        let random = Math.random() * totalWeight;

        for (const node of nodes) {
            random -= node.weight;
            if (random <= 0) return node;
        }

        return nodes[0];
    }
}
