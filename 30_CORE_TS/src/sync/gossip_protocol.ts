/**
 * KAIRON - Gossip Protocol
 * Epidemic-style peer synchronization with real network transport
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { HLC } from '../types';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface PeerInfo {
    nodeId: string;
    address: string;
    port: number;
    lastSeen: number;
    clock?: HLC;
    health: 'healthy' | 'degraded' | 'offline';
}

export interface GossipMessage {
    type: 'sync' | 'operations' | 'heartbeat' | 'discovery';
    from: string;
    to?: string;
    operations?: CausalOperation[];
    clock?: HLC;
    timestamp: number;
}

export interface GossipConfig {
    fanout: number;              // Number of peers to gossip to
    gossipInterval: number;      // Milliseconds between gossip rounds
    maxRetries: number;          // Max retries for failed gossips
    backoffMultiplier: number;   // Exponential backoff multiplier
    healthCheckInterval: number; // Milliseconds between health checks
    sendTimeoutMs: number;       // HTTP send timeout
}

/** Injectable transport function for testing */
export type TransportFn = (url: string, init: RequestInit) => Promise<Response>;

// ═══════════════════════════════════════════════════════════════════════════════
// GOSSIP PROTOCOL
// ═══════════════════════════════════════════════════════════════════════════════

export class GossipProtocol {
    private config: Required<GossipConfig>;
    private nodeId: string;
    private peers: Map<string, PeerInfo> = new Map();
    private gossipInterval: NodeJS.Timeout | null = null;
    private healthCheckInterval: NodeJS.Timeout | null = null;
    private retryAttempts: Map<string, number> = new Map();
    private transportFn: TransportFn;
    private messagesSent: number = 0;
    private messagesReceived: number = 0;
    private callbacks: {
        onGossipReceived?: (message: GossipMessage) => Promise<void>;
        onPeerDiscovered?: (peer: PeerInfo) => void;
        onPeerOffline?: (peer: PeerInfo) => void;
    } = {};

    constructor(
        nodeId: string,
        config: Partial<GossipConfig> = {},
        transportFn?: TransportFn
    ) {
        this.nodeId = nodeId;
        this.transportFn = transportFn ?? globalThis.fetch?.bind(globalThis) ?? (() => {
            throw new Error('No fetch implementation available. Provide a transportFn.');
        });
        this.config = {
            fanout: config.fanout ?? 3,
            gossipInterval: config.gossipInterval ?? 5000,
            maxRetries: config.maxRetries ?? 3,
            backoffMultiplier: config.backoffMultiplier ?? 2,
            healthCheckInterval: config.healthCheckInterval ?? 10000,
            sendTimeoutMs: config.sendTimeoutMs ?? 5000
        };
    }

    /**
     * Start gossip protocol
     */
    start(): void {
        // Start periodic gossip
        this.gossipInterval = setInterval(() => {
            this.performGossipRound().catch(err => {
                console.error('Gossip round failed:', err);
            });
        }, this.config.gossipInterval);

        // Start health checks
        this.healthCheckInterval = setInterval(() => {
            this.performHealthCheck();
        }, this.config.healthCheckInterval);
    }

    /**
     * Stop gossip protocol
     */
    stop(): void {
        if (this.gossipInterval) {
            clearInterval(this.gossipInterval);
            this.gossipInterval = null;
        }
        if (this.healthCheckInterval) {
            clearInterval(this.healthCheckInterval);
            this.healthCheckInterval = null;
        }
    }

    /**
     * Select peers for gossip using random selection
     */
    async selectPeers(allPeers: PeerInfo[], fanout: number): Promise<PeerInfo[]> {
        // Filter healthy peers
        const healthyPeers = allPeers.filter(p => p.health === 'healthy');

        if (healthyPeers.length <= fanout) {
            return healthyPeers;
        }

        // Random selection without replacement
        const selected: PeerInfo[] = [];
        const available = [...healthyPeers];

        for (let i = 0; i < fanout; i++) {
            const index = Math.floor(Math.random() * available.length);
            selected.push(available[index]);
            available.splice(index, 1);
        }

        return selected;
    }

    /**
     * Gossip operation to selected peers
     */
    async gossipOperation(op: CausalOperation, peers: PeerInfo[]): Promise<void> {
        const message: GossipMessage = {
            type: 'operations',
            from: this.nodeId,
            operations: [op],
            timestamp: Date.now()
        };

        const promises = peers.map(peer => this.sendGossip(message, peer));
        await Promise.allSettled(promises);
    }

    /**
     * Gossip multiple operations
     */
    async gossipOperations(ops: CausalOperation[], peers: PeerInfo[]): Promise<void> {
        const message: GossipMessage = {
            type: 'operations',
            from: this.nodeId,
            operations: ops,
            timestamp: Date.now()
        };

        const promises = peers.map(peer => this.sendGossip(message, peer));
        await Promise.allSettled(promises);
    }

    /**
     * Handle incoming gossip message
     */
    async handleGossip(message: GossipMessage, from: PeerInfo): Promise<void> {
        this.messagesReceived++;

        // Update peer's last seen
        const peer = this.peers.get(from.nodeId);
        if (peer) {
            peer.lastSeen = Date.now();
            peer.health = 'healthy';
            if (message.clock) {
                peer.clock = message.clock;
            }
        } else {
            // New peer discovered
            this.addPeer(from);
        }

        // Reset retry attempts on successful receive
        this.retryAttempts.delete(from.nodeId);

        // Invoke callback
        if (this.callbacks.onGossipReceived) {
            await this.callbacks.onGossipReceived(message);
        }
    }

    /**
     * Send gossip message to peer with retry logic
     */
    private async sendGossip(message: GossipMessage, peer: PeerInfo): Promise<void> {
        const retries = this.retryAttempts.get(peer.nodeId) || 0;

        try {
            const url = `http://${peer.address}:${peer.port}/gossip`;
            const response = await this.transportFn(url, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'X-Kairon-Node-Id': this.nodeId
                },
                body: JSON.stringify(message),
                signal: AbortSignal.timeout(this.config.sendTimeoutMs)
            });

            if (!response.ok) {
                throw new Error(`Gossip send failed: ${response.status} ${response.statusText}`);
            }

            this.messagesSent++;
            // Reset retry attempts on success
            this.retryAttempts.delete(peer.nodeId);

        } catch (error) {
            // Increment retry attempts
            this.retryAttempts.set(peer.nodeId, retries + 1);

            if (retries >= this.config.maxRetries) {
                // Mark peer as degraded
                peer.health = 'degraded';
                console.error(`Peer ${peer.nodeId} degraded after ${retries} retries`);
            } else {
                // Exponential backoff retry
                const backoff = this.config.gossipInterval * Math.pow(this.config.backoffMultiplier, retries);
                setTimeout(() => {
                    this.sendGossip(message, peer).catch(err => {
                        console.error(`Retry failed for peer ${peer.nodeId}:`, err);
                    });
                }, backoff);
            }
        }
    }

    /**
     * Perform gossip round
     */
    private async performGossipRound(): Promise<void> {
        const allPeers = Array.from(this.peers.values());
        if (allPeers.length === 0) {
            return;
        }

        // Select peers for this round
        const selectedPeers = await this.selectPeers(allPeers, this.config.fanout);

        // Send heartbeat to selected peers
        const heartbeat: GossipMessage = {
            type: 'heartbeat',
            from: this.nodeId,
            timestamp: Date.now()
        };

        await Promise.allSettled(
            selectedPeers.map(peer => this.sendGossip(heartbeat, peer))
        );
    }

    /**
     * Perform health check on all peers
     */
    private performHealthCheck(): void {
        const now = Date.now();
        const timeout = this.config.healthCheckInterval * 3; // 3x interval = offline

        for (const [peerId, peer] of this.peers.entries()) {
            if (now - peer.lastSeen > timeout) {
                if (peer.health !== 'offline') {
                    peer.health = 'offline';
                    if (this.callbacks.onPeerOffline) {
                        this.callbacks.onPeerOffline(peer);
                    }
                }
            } else if (now - peer.lastSeen > this.config.healthCheckInterval) {
                if (peer.health === 'healthy') {
                    peer.health = 'degraded';
                }
            }
        }
    }

    /**
     * Add peer
     */
    addPeer(peer: PeerInfo): void {
        this.peers.set(peer.nodeId, {
            ...peer,
            lastSeen: Date.now(),
            health: peer.health || 'healthy'
        });

        if (this.callbacks.onPeerDiscovered) {
            this.callbacks.onPeerDiscovered(peer);
        }
    }

    /**
     * Remove peer
     */
    removePeer(nodeId: string): void {
        this.peers.delete(nodeId);
        this.retryAttempts.delete(nodeId);
    }

    /**
     * Get all peers
     */
    getPeers(): PeerInfo[] {
        return Array.from(this.peers.values());
    }

    /**
     * Get healthy peers
     */
    getHealthyPeers(): PeerInfo[] {
        return Array.from(this.peers.values()).filter(p => p.health === 'healthy');
    }

    /**
     * Set callbacks
     */
    setCallbacks(callbacks: {
        onGossipReceived?: (message: GossipMessage) => Promise<void>;
        onPeerDiscovered?: (peer: PeerInfo) => void;
        onPeerOffline?: (peer: PeerInfo) => void;
    }): void {
        this.callbacks = callbacks;
    }

    /**
     * Get statistics
     */
    getStats(): {
        totalPeers: number;
        healthyPeers: number;
        degradedPeers: number;
        offlinePeers: number;
        gossipInterval: number;
        fanout: number;
        messagesSent: number;
        messagesReceived: number;
    } {
        const peers = Array.from(this.peers.values());
        return {
            totalPeers: peers.length,
            healthyPeers: peers.filter(p => p.health === 'healthy').length,
            degradedPeers: peers.filter(p => p.health === 'degraded').length,
            offlinePeers: peers.filter(p => p.health === 'offline').length,
            gossipInterval: this.config.gossipInterval,
            fanout: this.config.fanout,
            messagesSent: this.messagesSent,
            messagesReceived: this.messagesReceived
        };
    }
}
