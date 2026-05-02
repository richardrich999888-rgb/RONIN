/**
 * KAIRON - Peer Discovery
 * Multi-method peer discovery with real network transport
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { PeerInfo, TransportFn } from './gossip_protocol';
import dns from 'node:dns/promises';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface PeerDiscoveryConfig {
    methods: ('dns' | 'multicast' | 'static' | 'bootstrap')[];
    dnsSeeds?: string[];
    bootstrapPeers?: PeerInfo[];
    multicastAddress?: string;
    multicastPort?: number;
    defaultPort?: number;
    heartbeatInterval: number;
    peerTimeout: number;
}

// ═══════════════════════════════════════════════════════════════════════════════
// PEER DISCOVERY
// ═══════════════════════════════════════════════════════════════════════════════

export class PeerDiscovery {
    private config: Required<PeerDiscoveryConfig>;
    private nodeId: string;
    private selfInfo: PeerInfo;
    private discoveredPeers: Map<string, PeerInfo> = new Map();
    private heartbeatInterval: NodeJS.Timeout | null = null;
    private timeoutCheckInterval: NodeJS.Timeout | null = null;
    private transportFn: TransportFn;
    private callbacks: {
        onPeerDiscovered?: (peer: PeerInfo) => void;
        onPeerLost?: (peer: PeerInfo) => void;
    } = {};

    constructor(
        nodeId: string,
        selfInfo: PeerInfo,
        config: Partial<PeerDiscoveryConfig> = {},
        transportFn?: TransportFn
    ) {
        this.nodeId = nodeId;
        this.selfInfo = selfInfo;
        this.transportFn = transportFn ?? globalThis.fetch?.bind(globalThis) ?? (() => {
            throw new Error('No fetch implementation available. Provide a transportFn.');
        });
        this.config = {
            methods: config.methods ?? ['static'],
            dnsSeeds: config.dnsSeeds ?? [],
            bootstrapPeers: config.bootstrapPeers ?? [],
            multicastAddress: config.multicastAddress ?? '239.255.0.1',
            multicastPort: config.multicastPort ?? 5353,
            defaultPort: config.defaultPort ?? 8080,
            heartbeatInterval: config.heartbeatInterval ?? 5000,
            peerTimeout: config.peerTimeout ?? 30000
        };
    }

    /**
     * Start peer discovery
     */
    async start(): Promise<void> {
        // Discover using all configured methods
        for (const method of this.config.methods) {
            await this.discoverByMethod(method);
        }

        // Start heartbeat
        this.heartbeatInterval = setInterval(() => {
            this.heartbeat().catch(err => {
                console.error('Heartbeat failed:', err);
            });
        }, this.config.heartbeatInterval);

        // Start peer timeout check
        this.timeoutCheckInterval = setInterval(() => {
            this.checkPeerTimeouts();
        }, this.config.heartbeatInterval);
    }

    /**
     * Stop peer discovery
     */
    stop(): void {
        if (this.heartbeatInterval) {
            clearInterval(this.heartbeatInterval);
            this.heartbeatInterval = null;
        }
        if (this.timeoutCheckInterval) {
            clearInterval(this.timeoutCheckInterval);
            this.timeoutCheckInterval = null;
        }
    }

    /**
     * Discover peers
     */
    async discoverPeers(): Promise<PeerInfo[]> {
        const peers: PeerInfo[] = [];

        for (const method of this.config.methods) {
            const discovered = await this.discoverByMethod(method);
            peers.push(...discovered);
        }

        return this.deduplicatePeers(peers);
    }

    /**
     * Discover by specific method
     */
    private async discoverByMethod(method: string): Promise<PeerInfo[]> {
        switch (method) {
            case 'static':
                return this.discoverStatic();
            case 'bootstrap':
                return this.discoverBootstrap();
            case 'dns':
                return this.discoverDNS();
            case 'multicast':
                return this.discoverMulticast();
            default:
                return [];
        }
    }

    /**
     * Static peer discovery
     */
    private async discoverStatic(): Promise<PeerInfo[]> {
        const peers = this.config.bootstrapPeers.filter(
            peer => peer.nodeId !== this.nodeId
        );

        for (const peer of peers) {
            this.addPeer(peer);
        }

        return peers;
    }

    /**
     * Bootstrap peer discovery — queries bootstrap nodes for their peer lists
     */
    private async discoverBootstrap(): Promise<PeerInfo[]> {
        const peers: PeerInfo[] = [];

        for (const bootstrapPeer of this.config.bootstrapPeers) {
            try {
                const url = `http://${bootstrapPeer.address}:${bootstrapPeer.port}/peers`;
                const response = await this.transportFn(url, {
                    method: 'GET',
                    headers: {
                        'X-Kairon-Node-Id': this.nodeId,
                        'Accept': 'application/json'
                    },
                    signal: AbortSignal.timeout(5000)
                });

                if (response.ok) {
                    const peerList: PeerInfo[] = await response.json() as PeerInfo[];
                    for (const peer of peerList) {
                        if (peer.nodeId !== this.nodeId) {
                            this.addPeer(peer);
                            peers.push(peer);
                        }
                    }
                }
            } catch {
                // On network failure, still add the bootstrap peer directly
                if (bootstrapPeer.nodeId !== this.nodeId) {
                    this.addPeer(bootstrapPeer);
                    peers.push(bootstrapPeer);
                }
            }
        }

        return peers;
    }

    /**
     * DNS-based peer discovery — resolves DNS seed addresses to peer IPs
     */
    private async discoverDNS(): Promise<PeerInfo[]> {
        const peers: PeerInfo[] = [];

        for (const dnsSeed of this.config.dnsSeeds) {
            try {
                const addresses = await dns.resolve4(dnsSeed);

                for (const addr of addresses) {
                    const peer: PeerInfo = {
                        nodeId: `dns-${addr}-${this.config.defaultPort}`,
                        address: addr,
                        port: this.config.defaultPort,
                        lastSeen: Date.now(),
                        health: 'healthy'
                    };

                    if (peer.nodeId !== this.nodeId) {
                        this.addPeer(peer);
                        peers.push(peer);
                    }
                }
            } catch (error) {
                console.error(`DNS seed ${dnsSeed} failed:`, error);
            }
        }

        return peers;
    }

    /**
     * Multicast-based peer discovery (UDP multicast for LAN)
     */
    private async discoverMulticast(): Promise<PeerInfo[]> {
        // Multicast requires dgram which is not available in all environments
        return [];
    }

    /**
     * Register self with discovery service
     */
    async registerSelf(info: PeerInfo): Promise<void> {
        this.selfInfo = info;
    }

    /**
     * Send heartbeat to all known peers
     */
    async heartbeat(): Promise<void> {
        const now = Date.now();
        this.selfInfo.lastSeen = now;

        const heartbeatBody = JSON.stringify({
            nodeId: this.nodeId,
            timestamp: now,
            address: this.selfInfo.address,
            port: this.selfInfo.port
        });

        const promises = Array.from(this.discoveredPeers.values()).map(async (peer) => {
            try {
                const url = `http://${peer.address}:${peer.port}/heartbeat`;
                const response = await this.transportFn(url, {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json',
                        'X-Kairon-Node-Id': this.nodeId
                    },
                    body: heartbeatBody,
                    signal: AbortSignal.timeout(3000)
                });

                if (response.ok) {
                    peer.lastSeen = Date.now();
                    peer.health = 'healthy';
                }
            } catch {
                // Leave lastSeen unchanged; checkPeerTimeouts will handle expiry
            }
        });

        await Promise.allSettled(promises);
    }

    /**
     * Check for peer timeouts
     */
    private checkPeerTimeouts(): void {
        const now = Date.now();

        for (const [peerId, peer] of this.discoveredPeers.entries()) {
            if (now - peer.lastSeen > this.config.peerTimeout) {
                this.discoveredPeers.delete(peerId);
                if (this.callbacks.onPeerLost) {
                    this.callbacks.onPeerLost(peer);
                }
            }
        }
    }

    /**
     * Add discovered peer
     */
    private addPeer(peer: PeerInfo): void {
        if (peer.nodeId === this.nodeId) {
            return;
        }

        const existing = this.discoveredPeers.get(peer.nodeId);
        if (!existing) {
            this.discoveredPeers.set(peer.nodeId, {
                ...peer,
                lastSeen: Date.now(),
                health: 'healthy'
            });

            if (this.callbacks.onPeerDiscovered) {
                this.callbacks.onPeerDiscovered(peer);
            }
        } else {
            existing.address = peer.address;
            existing.port = peer.port;
            existing.lastSeen = Date.now();
        }
    }

    /**
     * Deduplicate peers by nodeId
     */
    private deduplicatePeers(peers: PeerInfo[]): PeerInfo[] {
        const seen = new Set<string>();
        const unique: PeerInfo[] = [];

        for (const peer of peers) {
            if (!seen.has(peer.nodeId)) {
                seen.add(peer.nodeId);
                unique.push(peer);
            }
        }

        return unique;
    }

    /**
     * Get all discovered peers
     */
    getPeers(): PeerInfo[] {
        return Array.from(this.discoveredPeers.values());
    }

    /**
     * Set callbacks
     */
    setCallbacks(callbacks: {
        onPeerDiscovered?: (peer: PeerInfo) => void;
        onPeerLost?: (peer: PeerInfo) => void;
    }): void {
        this.callbacks = callbacks;
    }

    /**
     * Get statistics
     */
    getStats(): {
        totalPeers: number;
        discoveryMethods: string[];
        heartbeatInterval: number;
    } {
        return {
            totalPeers: this.discoveredPeers.size,
            discoveryMethods: this.config.methods,
            heartbeatInterval: this.config.heartbeatInterval
        };
    }
}
