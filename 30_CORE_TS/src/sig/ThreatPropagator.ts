/**
 * KAIRON Core - ThreatPropagator
 * Propagates threat scores across the intelligence graph
 * 
 * Based on PoEMC specification - modified PageRank algorithm
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { IntelligenceGraph } from './IntelligenceGraph';
import { GraphNode } from './GraphNode';
import {
    EdgeType,
    PropagationRule,
    DEFAULT_PROPAGATION_RULES,
    ThreatAlert
} from './types';

/**
 * Propagation configuration
 */
export interface PropagationConfig {
    /** Custom propagation rules (overrides defaults) */
    rules?: PropagationRule[];
    /** Maximum total iterations */
    maxIterations: number;
    /** Convergence threshold */
    convergenceThreshold: number;
    /** Minimum score to propagate */
    minScoreToPropagate: number;
}

const DEFAULT_PROPAGATION_CONFIG: PropagationConfig = {
    maxIterations: 10,
    convergenceThreshold: 0.001,
    minScoreToPropagate: 0.3
};

/**
 * Propagation result
 */
export interface PropagationResult {
    /** Number of nodes affected */
    nodesAffected: number;
    /** Total iterations performed */
    iterations: number;
    /** Time taken in milliseconds */
    timeMs: number;
    /** Did the algorithm converge? */
    converged: boolean;
    /** Alerts generated */
    alerts: ThreatAlert[];
}

/**
 * ThreatPropagator - Spreads threat scores through the graph
 * 
 * Implements a modified PageRank-style algorithm where threat scores
 * propagate based on relationship types and edge weights.
 */
export class ThreatPropagator {
    private graph: IntelligenceGraph;
    private rules: Map<EdgeType, PropagationRule>;
    private config: PropagationConfig;

    constructor(graph: IntelligenceGraph, config: Partial<PropagationConfig> = {}) {
        this.graph = graph;
        this.config = { ...DEFAULT_PROPAGATION_CONFIG, ...config };

        // Initialize rules map
        this.rules = new Map();
        const rulesList = config.rules || DEFAULT_PROPAGATION_RULES;
        for (const rule of rulesList) {
            this.rules.set(rule.edgeType, rule);
        }
    }

    /**
     * Run threat propagation from a source node
     */
    propagateFrom(sourceNodeId: string): PropagationResult {
        const startTime = Date.now();
        const sourceNode = this.graph.getNode(sourceNodeId);

        if (!sourceNode || sourceNode.threatScore < this.config.minScoreToPropagate) {
            return {
                nodesAffected: 0,
                iterations: 0,
                timeMs: Date.now() - startTime,
                converged: true,
                alerts: []
            };
        }

        const alerts: ThreatAlert[] = [];
        const affected = new Set<string>();

        // BFS-based propagation
        const queue: Array<{ nodeId: string; hop: number; cumulativeScore: number }> = [
            { nodeId: sourceNodeId, hop: 0, cumulativeScore: sourceNode.threatScore }
        ];
        const visited = new Map<string, number>(); // nodeId -> best score seen

        while (queue.length > 0) {
            const { nodeId, hop, cumulativeScore } = queue.shift()!;

            // Check if we've already propagated a higher score
            if (visited.has(nodeId) && visited.get(nodeId)! >= cumulativeScore) {
                continue;
            }
            visited.set(nodeId, cumulativeScore);

            const node = this.graph.getNode(nodeId);
            if (!node) continue;

            // Propagate to neighbors via outgoing edges
            for (const edge of this.graph.getOutgoingEdges(nodeId)) {
                this.propagateAlongEdge(
                    edge.type, 'forward', node, edge.targetId,
                    cumulativeScore, hop,
                    queue, affected, alerts
                );
            }

            // Propagate to neighbors via incoming edges (backward propagation)
            for (const edge of this.graph.getIncomingEdges(nodeId)) {
                this.propagateAlongEdge(
                    edge.type, 'backward', node, edge.sourceId,
                    cumulativeScore, hop,
                    queue, affected, alerts
                );
            }
        }

        return {
            nodesAffected: affected.size,
            iterations: 1,
            timeMs: Date.now() - startTime,
            converged: true,
            alerts
        };
    }

    /**
     * Run full graph propagation (iterative)
     */
    propagateAll(): PropagationResult {
        const startTime = Date.now();
        const alerts: ThreatAlert[] = [];
        let totalAffected = 0;
        let iteration = 0;
        let maxDelta = Infinity;

        while (iteration < this.config.maxIterations && maxDelta > this.config.convergenceThreshold) {
            maxDelta = 0;

            // Get all high-threat nodes as sources
            const sources = this.graph.getAllNodes()
                .filter(n => n.threatScore >= this.config.minScoreToPropagate)
                .sort((a, b) => b.threatScore - a.threatScore);

            for (const source of sources) {
                const result = this.propagateFrom(source.id);
                totalAffected += result.nodesAffected;
                alerts.push(...result.alerts);

                // Track convergence (simplified)
                if (result.nodesAffected > 0) {
                    maxDelta = Math.max(maxDelta, this.config.convergenceThreshold + 0.001);
                }
            }

            iteration++;
        }

        return {
            nodesAffected: totalAffected,
            iterations: iteration,
            timeMs: Date.now() - startTime,
            converged: maxDelta <= this.config.convergenceThreshold,
            alerts
        };
    }

    /**
     * Calculate propagated score to a neighbor
     */
    calculatePropagatedScore(
        sourceScore: number,
        edgeType: EdgeType,
        edgeWeight: number,
        hop: number
    ): number {
        const rule = this.rules.get(edgeType);
        if (!rule) return 0;

        if (hop >= rule.maxHops) return 0;

        // Apply rule factor, edge weight, and decay
        const decayMultiplier = Math.pow(1 - rule.decayPerHop, hop);
        return sourceScore * rule.factor * edgeWeight * decayMultiplier;
    }

    // --- Private Methods ---

    private propagateAlongEdge(
        edgeType: EdgeType,
        direction: 'forward' | 'backward',
        sourceNode: GraphNode,
        targetNodeId: string,
        cumulativeScore: number,
        hop: number,
        queue: Array<{ nodeId: string; hop: number; cumulativeScore: number }>,
        affected: Set<string>,
        alerts: ThreatAlert[]
    ): void {
        const rule = this.rules.get(edgeType);
        if (!rule) return;

        // Check if direction is allowed
        if (rule.direction !== 'both' && rule.direction !== direction) return;

        // Check hop limit
        if (hop >= rule.maxHops) return;

        const targetNode = this.graph.getNode(targetNodeId);
        if (!targetNode) return;

        // Get edge for weight
        const edge = direction === 'forward'
            ? this.graph.getEdge(sourceNode.id, targetNodeId, edgeType)
            : this.graph.getEdge(targetNodeId, sourceNode.id, edgeType);

        const edgeWeight = edge?.getEffectiveWeight() || 1.0;

        // Calculate propagated score
        const propagatedScore = this.calculatePropagatedScore(
            cumulativeScore, edgeType, edgeWeight, hop
        );

        if (propagatedScore <= 0) return;

        // Apply to target node
        const wasApplied = targetNode.applyPropagatedScore(propagatedScore, sourceNode.id);

        if (wasApplied) {
            affected.add(targetNodeId);

            // Check for alert threshold
            if (targetNode.isHighRisk()) {
                alerts.push({
                    id: `propagated_alert_${Date.now()}_${targetNodeId}`,
                    nodeId: targetNodeId,
                    previousScore: targetNode.getMetadata<number>('originalScore') || 0,
                    newScore: targetNode.threatScore,
                    classification: targetNode.classification,
                    triggeredAt: Date.now(),
                    reason: `Threat propagated from ${sourceNode.id} via ${edgeType}`,
                    relatedNodes: [sourceNode.id]
                });
            }

            // Add to queue for further propagation
            queue.push({
                nodeId: targetNodeId,
                hop: hop + 1,
                cumulativeScore: propagatedScore
            });
        }
    }
}
