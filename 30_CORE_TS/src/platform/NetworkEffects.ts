/**
 * KAIRON - Network Effects Engine
 * Creates exponential value growth through network effects
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';

export interface NetworkNode {
    nodeId: string;
    connections: string[];
    value: number; // Value contributed to network
    receivedValue: number; // Value received from network
    networkScore: number; // Overall network contribution score
    joinedAt: number;
    lastActivity: number;
}

export interface NetworkMetrics {
    totalNodes: number;
    totalConnections: number;
    averageConnections: number;
    networkDensity: number; // 0-1, how connected the network is
    networkValue: number; // Total value in network
    networkEffectMultiplier: number; // How much value increases per node
    criticalMass: boolean; // Has network reached critical mass?
}

export interface NetworkEffect {
    type: 'direct' | 'indirect' | 'data' | 'platform';
    strength: number; // 0-1
    description: string;
}

export class NetworkEffectsEngine {
    private nodes: Map<string, NetworkNode>;
    private connections: Map<string, Set<string>>; // Bidirectional connections
    private networkEffects: NetworkEffect[];
    private metrics: NetworkMetrics;

    constructor() {
        this.nodes = new Map();
        this.connections = new Map();
        this.networkEffects = [];
        this.metrics = {
            totalNodes: 0,
            totalConnections: 0,
            averageConnections: 0,
            networkDensity: 0,
            networkValue: 0,
            networkEffectMultiplier: 1.0,
            criticalMass: false
        };
    }

    /**
     * Add a node to the network
     */
    addNode(nodeId: string, initialValue: number = 1): NetworkNode {
        const networkNode: NetworkNode = {
            nodeId,
            connections: [],
            value: initialValue,
            receivedValue: 0,
            networkScore: 0,
            joinedAt: Date.now(),
            lastActivity: Date.now()
        };

        this.nodes.set(nodeId, networkNode);
        this.connections.set(nodeId, new Set());
        this.updateMetrics();
        
        return networkNode;
    }

    /**
     * Connect two nodes (creates network effect)
     */
    connectNodes(nodeId1: string, nodeId2: string): void {
        const node1 = this.nodes.get(nodeId1);
        const node2 = this.nodes.get(nodeId2);
        
        if (!node1 || !node2) {
            throw new Error('One or both nodes not found');
        }

        // Add bidirectional connection
        const conn1 = this.connections.get(nodeId1)!;
        const conn2 = this.connections.get(nodeId2)!;
        
        if (!conn1.has(nodeId2)) {
            conn1.add(nodeId2);
            node1.connections.push(nodeId2);
        }
        
        if (!conn2.has(nodeId1)) {
            conn2.add(nodeId1);
            node2.connections.push(nodeId1);
        }

        // Calculate network value increase
        const valueIncrease = this.calculateConnectionValue(node1, node2);
        node1.receivedValue += valueIncrease;
        node2.receivedValue += valueIncrease;
        this.metrics.networkValue += valueIncrease * 2;

        this.updateNetworkScores();
        this.updateMetrics();
        this.detectNetworkEffects();
    }

    /**
     * Calculate value increase from connection
     */
    private calculateConnectionValue(node1: NetworkNode, node2: NetworkNode): number {
        // Metcalfe's Law: Value = n² (simplified)
        // Each connection adds value proportional to network size
        const baseValue = (node1.value + node2.value) / 2;
        const networkSize = this.nodes.size;
        const connectionValue = baseValue * Math.log(networkSize + 1);
        
        return connectionValue;
    }

    /**
     * Update network scores for all nodes
     */
    private updateNetworkScores(): void {
        for (const node of this.nodes.values()) {
            // Network score = own value + received value + connection count bonus
            const connectionBonus = node.connections.length * 0.1;
            node.networkScore = node.value + node.receivedValue + connectionBonus;
        }
    }

    /**
     * Detect network effects
     */
    private detectNetworkEffects(): void {
        this.networkEffects = [];

        const totalNodes = this.nodes.size;
        const totalConnections = this.metrics.totalConnections;
        const avgConnections = totalNodes > 0 ? totalConnections / totalNodes : 0;

        // Direct network effects (Metcalfe's Law)
        if (totalNodes > 10) {
            this.networkEffects.push({
                type: 'direct',
                strength: Math.min(1, totalNodes / 100),
                description: `Direct network effects: ${totalNodes} nodes create ${totalNodes * totalNodes} potential connections`
            });
        }

        // Indirect network effects (Reed's Law)
        if (totalNodes > 50) {
            const groups = Math.pow(2, totalNodes); // Potential groups
            this.networkEffects.push({
                type: 'indirect',
                strength: Math.min(1, Math.log(groups) / 20),
                description: `Indirect network effects: ${totalNodes} nodes enable ${groups.toExponential()} potential groups`
            });
        }

        // Data network effects
        if (this.metrics.networkValue > 1000) {
            this.networkEffects.push({
                type: 'data',
                strength: Math.min(1, this.metrics.networkValue / 10000),
                description: `Data network effects: ${this.metrics.networkValue.toFixed(0)} units of value in network`
            });
        }

        // Platform network effects
        if (avgConnections > 5) {
            this.networkEffects.push({
                type: 'platform',
                strength: Math.min(1, avgConnections / 20),
                description: `Platform network effects: Average ${avgConnections.toFixed(1)} connections per node`
            });
        }

        // Calculate network effect multiplier
        const totalStrength = this.networkEffects.reduce((sum, e) => sum + e.strength, 0);
        this.metrics.networkEffectMultiplier = 1.0 + (totalStrength * 0.5); // Up to 1.5x multiplier
    }

    /**
     * Update network metrics
     */
    private updateMetrics(): void {
        this.metrics.totalNodes = this.nodes.size;
        
        let totalConnections = 0;
        for (const conns of this.connections.values()) {
            totalConnections += conns.size;
        }
        this.metrics.totalConnections = totalConnections;
        this.metrics.averageConnections = this.metrics.totalNodes > 0 
            ? totalConnections / this.metrics.totalNodes 
            : 0;

        // Calculate network density (actual connections / possible connections)
        const possibleConnections = this.metrics.totalNodes * (this.metrics.totalNodes - 1) / 2;
        this.metrics.networkDensity = possibleConnections > 0 
            ? totalConnections / possibleConnections 
            : 0;

        // Calculate total network value
        let totalValue = 0;
        for (const node of this.nodes.values()) {
            totalValue += node.value + node.receivedValue;
        }
        this.metrics.networkValue = totalValue;

        // Check critical mass (when network effects become self-sustaining)
        this.metrics.criticalMass = 
            this.metrics.totalNodes >= 100 &&
            this.metrics.networkDensity >= 0.1 &&
            this.metrics.networkEffectMultiplier >= 1.2;
    }

    /**
     * Get network value for a node
     */
    getNodeNetworkValue(nodeId: string): number {
        const node = this.nodes.get(nodeId);
        if (!node) {
            return 0;
        }

        // Value = own value + received value * network multiplier
        return (node.value + node.receivedValue) * this.metrics.networkEffectMultiplier;
    }

    /**
     * Get network metrics
     */
    getMetrics(): NetworkMetrics {
        return { ...this.metrics };
    }

    /**
     * Get detected network effects
     */
    getNetworkEffects(): NetworkEffect[] {
        return [...this.networkEffects];
    }

    /**
     * Calculate switching cost (how hard it is to leave network)
     */
    calculateSwitchingCost(nodeId: string): number {
        const node = this.nodes.get(nodeId);
        if (!node) {
            return 0;
        }

        // Switching cost = connections * value * time invested
        const timeInvested = (Date.now() - node.joinedAt) / (1000 * 60 * 60 * 24); // days
        const connectionCost = node.connections.length * 10;
        const valueCost = node.receivedValue * 5;
        const timeCost = timeInvested * 2;

        return connectionCost + valueCost + timeCost;
    }

    /**
     * Get network health score
     */
    getNetworkHealthScore(): number {
        // Score based on multiple factors
        const nodeScore = Math.min(100, this.metrics.totalNodes * 2);
        const densityScore = this.metrics.networkDensity * 50;
        const effectScore = (this.metrics.networkEffectMultiplier - 1) * 100;
        const criticalMassScore = this.metrics.criticalMass ? 20 : 0;

        return Math.min(100, nodeScore + densityScore + effectScore + criticalMassScore);
    }
}




















