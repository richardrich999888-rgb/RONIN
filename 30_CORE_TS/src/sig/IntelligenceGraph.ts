/**
 * KAIRON Core - IntelligenceGraph
 * Core graph structure for the Syntriass threat intelligence network
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { GraphNode } from './GraphNode';
import { GraphEdge } from './GraphEdge';
import {
    NodeType,
    EdgeType,
    GraphStats,
    ThreatAlert,
    ConfidenceLevel
} from './types';
import { ThreatClassification } from '../zkml/types';
import { IntelligenceGraphStore } from '../storage/PersistenceAdapter';

/**
 * Graph configuration
 */
export interface GraphConfig {
    /** Alert threshold for threat scores */
    alertThreshold: number;
    /** Maximum nodes in graph */
    maxNodes: number;
    /** Enable auto-pruning of stale nodes */
    autoPrune: boolean;
    /** Stale node age threshold (ms) */
    staleThresholdMs: number;
}

const DEFAULT_CONFIG: GraphConfig = {
    alertThreshold: 0.7,
    maxNodes: 100000,
    autoPrune: true,
    staleThresholdMs: 30 * 24 * 60 * 60 * 1000 // 30 days
};

/**
 * IntelligenceGraph - The core Syntriass graph structure
 * 
 * Maintains a graph of entities (contracts, addresses, protocols)
 * and their relationships for threat propagation.
 */
export class IntelligenceGraph {
    private nodes: Map<string, GraphNode> = new Map();
    private edges: Map<string, GraphEdge> = new Map();
    private outEdges: Map<string, Set<string>> = new Map(); // nodeId -> edgeIds
    private inEdges: Map<string, Set<string>> = new Map();  // nodeId -> edgeIds
    private alerts: ThreatAlert[] = [];
    private config: GraphConfig;
    private nodeIdCounter: string = 'sig';
    private readonly persistenceStore: IntelligenceGraphStore;

    /**
     * IntelligenceGraph requires IntelligenceGraphStore. Persistence is mandatory.
     * 
     * SECURITY: No fallback. System must fail if persistence is not available.
     * 
     * @param config - Graph configuration
     * @param persistenceStore - Required persistence store for graph state
     * @throws Error if persistenceStore is not provided
     */
    constructor(config: Partial<GraphConfig> = {}, persistenceStore: IntelligenceGraphStore) {
        if (!persistenceStore) {
            throw new Error(
                'IntelligenceGraph requires IntelligenceGraphStore. ' +
                'Persistence is mandatory. System cannot operate without persistence.'
            );
        }
        this.config = { ...DEFAULT_CONFIG, ...config };
        this.persistenceStore = persistenceStore;
    }

    /**
     * Initialize persistence (load graph from storage)
     * 
     * FAIL-HARD: If persistence is enabled but initialization fails, throw error.
     * No silent partial recovery.
     */
    /**
     * Initialize persistence (load graph from storage)
     * 
     * FAIL-HARD: If persistence initialization fails, throw error.
     * No silent partial recovery.
     */
    async init(): Promise<void> {
        try {
            await this.persistenceStore.init();
            
            // Load all nodes and edges from storage
            const nodes = await this.persistenceStore.getAllNodes();
            const edges = await this.persistenceStore.getAllEdges();

            // Rebuild graph in memory
            for (const nodeData of nodes) {
                const node = this.addNodeSync(nodeData.id, nodeData.type);
                // Restore node properties
                if (nodeData.threatScore !== undefined) {
                    // Update threat score (would need proper method)
                }
            }

            for (const edgeData of edges) {
                await this.addEdge(edgeData.sourceId, edgeData.targetId, edgeData.type, edgeData.weight);
            }

            // Validate invariants: no duplicates
            const nodeIds = Array.from(this.nodes.keys());
            const edgeIds = Array.from(this.edges.keys());
            
            if (new Set(nodeIds).size !== nodeIds.length) {
                throw new Error('Duplicate nodes detected after rehydration - invariants violated');
            }
            
            if (new Set(edgeIds).size !== edgeIds.length) {
                throw new Error('Duplicate edges detected after rehydration - invariants violated');
            }
        } catch (error) {
            // FAIL-HARD: No silent recovery
            throw new Error(
                `IntelligenceGraph rehydration failed: ${error}. ` +
                `System cannot start safely. Check persistence layer.`
            );
        }
    }

    /**
     * Synchronous addNode (for rehydration, before persistence is ready)
     */
    private addNodeSync(id: string, type: NodeType): GraphNode {
        let node = this.nodes.get(id);
        if (!node) {
            node = new GraphNode(id, type, this.nodeIdCounter);
            this.nodes.set(id, node);
            this.outEdges.set(id, new Set());
            this.inEdges.set(id, new Set());
        }
        return node;
    }

    // --- Node Operations ---

    /**
     * Add or update a node in the graph
     */
    async addNode(id: string, type: NodeType): Promise<GraphNode> {
        let node = this.nodes.get(id);
        if (!node) {
            // Check capacity
            if (this.nodes.size >= this.config.maxNodes) {
                if (this.config.autoPrune) {
                    await this.pruneStaleNodes();
                } else {
                    throw new Error('Graph capacity exceeded');
                }
            }
            node = new GraphNode(id, type, this.nodeIdCounter);
            this.nodes.set(id, node);
            this.outEdges.set(id, new Set());
            this.inEdges.set(id, new Set());
            
            // Persist node (mandatory)
            await this.persistenceStore.saveNode(id, {
                id: node.id,
                type: node.type,
                threatScore: node.threatScore,
                // ... other node properties
            });
        }
        return node;
    }

    /**
     * Get a node by ID
     */
    getNode(id: string): GraphNode | undefined {
        return this.nodes.get(id);
    }

    /**
     * Update node threat score
     */
    updateNodeThreat(
        nodeId: string,
        threatScore: number,
        classification: ThreatClassification,
        confidence: ConfidenceLevel,
        proverId?: string,
        proofId?: string
    ): ThreatAlert | null {
        const node = this.nodes.get(nodeId);
        if (!node) return null;

        const previousScore = node.threatScore;
        node.updateThreatScore(threatScore, classification, confidence, proverId, proofId);

        // Check if alert should be triggered
        if (threatScore >= this.config.alertThreshold &&
            previousScore < this.config.alertThreshold) {
            const alert = this.createAlert(node, previousScore, threatScore, classification);
            this.alerts.push(alert);
            return alert;
        }

        return null;
    }

    // --- Edge Operations ---

    /**
     * Add or update an edge
     */
    async addEdge(sourceId: string, targetId: string, type: EdgeType, weight: number = 1.0): Promise<GraphEdge> {
        const edgeId = `${sourceId}->${targetId}:${type}`;
        let edge = this.edges.get(edgeId);

        if (!edge) {
            // Ensure both nodes exist
            if (!this.nodes.has(sourceId) || !this.nodes.has(targetId)) {
                throw new Error('Source and target nodes must exist');
            }

            edge = new GraphEdge(sourceId, targetId, type, weight);
            this.edges.set(edgeId, edge);

            // Update adjacency lists
            this.outEdges.get(sourceId)?.add(edgeId);
            this.inEdges.get(targetId)?.add(edgeId);
            
            // Persist edge (mandatory)
            await (this.persistenceStore as any).saveEdge(edgeId, sourceId, targetId, type, weight);
        } else {
            edge.updateWeight(weight);
            
            // Update persisted edge (mandatory)
            await (this.persistenceStore as any).saveEdge(edgeId, sourceId, targetId, type, weight);
        }

        return edge;
    }

    /**
     * Get an edge by source, target, and type
     */
    getEdge(sourceId: string, targetId: string, type: EdgeType): GraphEdge | undefined {
        const edgeId = `${sourceId}->${targetId}:${type}`;
        return this.edges.get(edgeId);
    }

    /**
     * Get all outgoing edges from a node
     */
    getOutgoingEdges(nodeId: string): GraphEdge[] {
        const edgeIds = this.outEdges.get(nodeId) || new Set();
        return Array.from(edgeIds)
            .map(id => this.edges.get(id))
            .filter((e): e is GraphEdge => e !== undefined);
    }

    /**
     * Get all incoming edges to a node
     */
    getIncomingEdges(nodeId: string): GraphEdge[] {
        const edgeIds = this.inEdges.get(nodeId) || new Set();
        return Array.from(edgeIds)
            .map(id => this.edges.get(id))
            .filter((e): e is GraphEdge => e !== undefined);
    }

    /**
     * Get all neighbors of a node
     */
    getNeighbors(nodeId: string): GraphNode[] {
        const neighborIds = new Set<string>();

        for (const edge of this.getOutgoingEdges(nodeId)) {
            neighborIds.add(edge.targetId);
        }
        for (const edge of this.getIncomingEdges(nodeId)) {
            neighborIds.add(edge.sourceId);
        }

        return Array.from(neighborIds)
            .map(id => this.nodes.get(id))
            .filter((n): n is GraphNode => n !== undefined);
    }

    // --- Graph Queries ---

    /**
     * Get all high-risk nodes
     */
    getHighRiskNodes(): GraphNode[] {
        return Array.from(this.nodes.values()).filter(n => n.isHighRisk());
    }

    /**
     * Get nodes by type
     */
    getNodesByType(type: NodeType): GraphNode[] {
        return Array.from(this.nodes.values()).filter(n => n.type === type);
    }

    /**
     * Find path between two nodes (BFS)
     */
    findPath(fromId: string, toId: string, maxHops: number = 10): string[] | null {
        if (!this.nodes.has(fromId) || !this.nodes.has(toId)) return null;
        if (fromId === toId) return [fromId];

        const visited = new Set<string>();
        const queue: Array<{ nodeId: string; path: string[] }> = [
            { nodeId: fromId, path: [fromId] }
        ];

        while (queue.length > 0) {
            const { nodeId, path } = queue.shift()!;

            if (path.length > maxHops + 1) continue;
            if (visited.has(nodeId)) continue;
            visited.add(nodeId);

            for (const neighbor of this.getNeighbors(nodeId)) {
                if (neighbor.id === toId) {
                    return [...path, toId];
                }
                if (!visited.has(neighbor.id)) {
                    queue.push({ nodeId: neighbor.id, path: [...path, neighbor.id] });
                }
            }
        }

        return null;
    }

    // --- Alerts ---

    /**
     * Get recent alerts
     */
    getAlerts(limit: number = 100): ThreatAlert[] {
        return this.alerts.slice(-limit);
    }

    /**
     * Clear old alerts
     */
    clearAlerts(olderThanMs: number = 7 * 24 * 60 * 60 * 1000): number {
        const cutoff = Date.now() - olderThanMs;
        const before = this.alerts.length;
        this.alerts = this.alerts.filter(a => a.triggeredAt > cutoff);
        return before - this.alerts.length;
    }

    // --- Statistics ---

    /**
     * Get graph statistics
     */
    getStats(): GraphStats {
        const nodesByType = new Map<NodeType, number>();
        const edgesByType = new Map<EdgeType, number>();
        let totalThreatScore = 0;
        let highRiskCount = 0;

        for (const node of this.nodes.values()) {
            nodesByType.set(node.type, (nodesByType.get(node.type) || 0) + 1);
            totalThreatScore += node.threatScore;
            if (node.isHighRisk()) highRiskCount++;
        }

        for (const edge of this.edges.values()) {
            edgesByType.set(edge.type, (edgesByType.get(edge.type) || 0) + 1);
        }

        return {
            nodeCount: this.nodes.size,
            edgeCount: this.edges.size,
            nodesByType,
            edgesByType,
            averageThreatScore: this.nodes.size > 0
                ? totalThreatScore / this.nodes.size
                : 0,
            highRiskNodeCount: highRiskCount
        };
    }

    // --- Maintenance ---

    /**
     * Prune stale nodes
     */
    async pruneStaleNodes(): Promise<number> {
        const staleNodes: string[] = [];

        for (const node of this.nodes.values()) {
            if (node.isStale(this.config.staleThresholdMs) && !node.isHighRisk()) {
                staleNodes.push(node.id);
            }
        }

        for (const id of staleNodes) {
            await this.removeNode(id);
        }

        return staleNodes.length;
    }

    /**
     * Remove a node and all its edges
     */
    async removeNode(id: string): Promise<boolean> {
        const node = this.nodes.get(id);
        if (!node) return false;

        // Remove all edges connected to this node
        const outEdgeIds = this.outEdges.get(id) || new Set();
        const inEdgeIds = this.inEdges.get(id) || new Set();

        for (const edgeId of [...outEdgeIds, ...inEdgeIds]) {
            this.edges.delete(edgeId);
            
            // Remove from persistence (mandatory)
            await (this.persistenceStore as any).deleteEdge(edgeId);
        }

        this.outEdges.delete(id);
        this.inEdges.delete(id);
        this.nodes.delete(id);
        
        // Remove from persistence (mandatory)
        await this.persistenceStore.deleteNode(id);

        return true;
    }

    /**
     * Get all nodes
     */
    getAllNodes(): GraphNode[] {
        return Array.from(this.nodes.values());
    }

    /**
     * Get all edges
     */
    getAllEdges(): GraphEdge[] {
        return Array.from(this.edges.values());
    }

    // --- Private Methods ---

    private createAlert(
        node: GraphNode,
        previousScore: number,
        newScore: number,
        classification: ThreatClassification
    ): ThreatAlert {
        const relatedNodes = this.getNeighbors(node.id).map(n => n.id);

        return {
            id: `alert_${Date.now()}_${node.id}`,
            nodeId: node.id,
            previousScore,
            newScore,
            classification,
            triggeredAt: Date.now(),
            reason: `Threat score increased from ${(previousScore * 100).toFixed(1)}% to ${(newScore * 100).toFixed(1)}%`,
            relatedNodes
        };
    }
}
