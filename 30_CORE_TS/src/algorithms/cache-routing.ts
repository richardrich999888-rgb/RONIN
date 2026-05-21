/**
 * NOVEL COMPONENT #8: Cache-Aware Inference Routing Algorithm
 * 
 * Routes LLM inference requests to maximize KV cache hit rates.
 * 
 * NOVELTY:
 * - Load balancing exists (many algorithms)
 * - Content-aware routing exists (CDNs)
 * - NVIDIA Dynamo has basic prefix matching
 * - CRDT-informed cache routing is NOVEL
 * - Predictive cache hit scoring is NOVEL
 * - Adaptive routing weight learning is NOVEL
 * 
 * PATENT CLAIM:
 * A method for routing inference requests in distributed LLM systems, comprising:
 * maintaining distributed KV cache state as CRDT; predicting cache hit probability
 * based on prefix matching; computing composite routing score from cache, load,
 * and latency; weighting cache component by entry recency; routing request to
 * node with highest score; recording outcomes to adapt weights.
 * 
 * @module kairon/algorithms/cache-routing
 */

import { HLCTimestamp } from '../core/types';
import {
    KVCacheStateCRDT,
    KVCacheEntryCRDT,
    findPrefixMatches,
    estimateCacheHitRatio,
} from '../crdt/kv-cache-entry';

// ============================================================================
// NODE STATE
// ============================================================================

/**
 * State of a compute node.
 */
export interface NodeState {
    /** Unique node identifier */
    nodeId: string;

    /** KV cache state (replicated via CRDT) */
    kvCacheState: KVCacheStateCRDT;

    /** Current load (0.0 = idle, 1.0 = full) */
    currentLoad: number;

    /** Maximum concurrent requests */
    capacity: number;

    /** Recent average latency (ms) */
    avgLatencyMs: number;

    /** Recent p99 latency (ms) */
    p99LatencyMs: number;

    /** Memory usage (bytes) */
    memoryUsedBytes: number;

    /** Total memory (bytes) */
    memoryTotalBytes: number;

    /** Last heartbeat timestamp */
    lastHeartbeat: number;

    /** Whether node is healthy */
    isHealthy: boolean;
}

/**
 * Inference request to route.
 */
export interface InferenceRequest {
    /** Request identifier */
    requestId: string;

    /** Input token sequence */
    inputTokens: number[];

    /** Model identifier */
    modelId: string;

    /** Maximum tokens to generate */
    maxNewTokens: number;

    /** Priority (higher = more important) */
    priority: number;

    /** Deadline (ms since epoch, 0 = no deadline) */
    deadline: number;
}

/**
 * Routing decision.
 */
export interface RoutingDecision {
    /** Target node for this request */
    targetNode: string;

    /** Predicted cache hit ratio */
    predictedCacheHitRatio: number;

    /** Load score component */
    loadScore: number;

    /** Latency score component */
    latencyScore: number;

    /** Cache score component */
    cacheScore: number;

    /** Final composite score */
    compositeScore: number;

    /** Routing timestamp */
    routedAt: number;
}

/**
 * Outcome of a routed request (for learning).
 */
export interface RoutingOutcome {
    /** Request that was routed */
    requestId: string;

    /** Node it was routed to */
    nodeId: string;

    /** Predicted cache hit ratio */
    predictedCacheHit: number;

    /** Actual cache hit ratio achieved */
    actualCacheHit: number;

    /** Actual latency (ms) */
    actualLatencyMs: number;

    /** Whether request succeeded */
    success: boolean;
}

// ============================================================================
// ROUTING CONFIGURATION
// ============================================================================

/**
 * Configuration for cache-aware routing.
 */
export interface RoutingConfig {
    /** Weight for cache score (0-1) */
    cacheWeight: number;

    /** Weight for load score (0-1) */
    loadWeight: number;

    /** Weight for latency score (0-1) */
    latencyWeight: number;

    /** Recency half-life for cache entries (ms) */
    cacheRecencyHalfLifeMs: number;

    /** Load threshold above which to penalize */
    highLoadThreshold: number;

    /** Latency normalization factor (ms) */
    latencyNormalizationMs: number;

    /** Minimum healthy nodes before fallback */
    minHealthyNodes: number;

    /** Enable adaptive weight learning */
    enableAdaptiveLearning: boolean;

    /** Learning rate for weight updates */
    learningRate: number;
}

/**
 * Default routing configuration.
 */
export const DEFAULT_ROUTING_CONFIG: RoutingConfig = {
    cacheWeight: 0.5,
    loadWeight: 0.3,
    latencyWeight: 0.2,
    cacheRecencyHalfLifeMs: 60000,  // 1 minute
    highLoadThreshold: 0.8,
    latencyNormalizationMs: 100,
    minHealthyNodes: 1,
    enableAdaptiveLearning: true,
    learningRate: 0.01,
};

// ============================================================================
// CACHE HIT PREDICTION
// ============================================================================

/**
 * NOVEL: Predict cache hit ratio for request on specific node.
 * 
 * Uses CRDT-synchronized cache state to estimate hit probability.
 */
export function predictCacheHitRatio(
    request: InferenceRequest,
    nodeState: NodeState,
    config: RoutingConfig
): number {
    // Find prefix matches
    const matches = findPrefixMatches(nodeState.kvCacheState, request.inputTokens);

    if (matches.length === 0) {
        return 0;
    }

    // Best match (longest prefix)
    const bestMatch = matches[0];
    const prefixRatio = bestMatch.prefixLength / request.inputTokens.length;

    // Weight by recency
    const entry = bestMatch.entry;
    const ageMs = Date.now() - entry.accessMetadata.lastAccessTime.physicalTime;
    const recencyWeight = Math.exp(-ageMs * Math.LN2 / config.cacheRecencyHalfLifeMs);

    return prefixRatio * recencyWeight;
}

/**
 * NOVEL: Compute load score for a node.
 * 
 * Higher score = better (less loaded).
 */
export function computeLoadScore(nodeState: NodeState, config: RoutingConfig): number {
    // Linear score with penalty above threshold
    let score = 1 - nodeState.currentLoad;

    if (nodeState.currentLoad > config.highLoadThreshold) {
        // Apply additional penalty
        const excess = nodeState.currentLoad - config.highLoadThreshold;
        score -= excess * 2;
    }

    // Clamp to [0, 1]
    return Math.max(0, Math.min(1, score));
}

/**
 * NOVEL: Compute latency score for a node.
 * 
 * Higher score = better (lower latency).
 */
export function computeLatencyScore(nodeState: NodeState, config: RoutingConfig): number {
    // Inverse relationship with normalization
    const normalizedLatency = nodeState.avgLatencyMs / config.latencyNormalizationMs;
    return 1 / (1 + normalizedLatency);
}

/**
 * NOVEL: Compute composite routing score.
 */
export function computeRoutingScore(
    request: InferenceRequest,
    nodeState: NodeState,
    config: RoutingConfig
): {
    cacheScore: number;
    loadScore: number;
    latencyScore: number;
    compositeScore: number;
} {
    // Component scores
    const cacheHitRatio = predictCacheHitRatio(request, nodeState, config);
    const cacheScore = cacheHitRatio * config.cacheWeight;

    const loadScore = computeLoadScore(nodeState, config) * config.loadWeight;

    const latencyScore = computeLatencyScore(nodeState, config) * config.latencyWeight;

    // Capacity check - if node can't handle request, score is 0
    const canHandle = nodeState.currentLoad < 1.0 && nodeState.isHealthy;

    const compositeScore = canHandle ? (cacheScore + loadScore + latencyScore) : 0;

    return {
        cacheScore,
        loadScore,
        latencyScore,
        compositeScore,
    };
}

// ============================================================================
// ROUTER
// ============================================================================

/**
 * NOVEL: Cache-Aware Inference Router.
 * 
 * Routes requests to maximize cache hits while balancing load.
 */
export class CacheAwareRouter {
    private config: RoutingConfig;
    private clusterState: Map<string, NodeState>;
    private outcomes: RoutingOutcome[];
    private routingHistory: Map<string, RoutingDecision>;

    /**
     * Create a cache-aware router with optional configuration.
     * 
     * @param config - Partial configuration. Missing values use smart defaults.
     * 
     * @example
     * // Simple: Just specify weights (customer-friendly)
     * const router = new CacheAwareRouter({
     *   cacheWeight: 0.6,
     *   loadWeight: 0.3,
     *   latencyWeight: 0.1
     * });
     * 
     * // Advanced: Override specific settings
     * const router = new CacheAwareRouter({
     *   cacheWeight: 0.7,
     *   enableAdaptiveLearning: false
     * });
     */
    constructor(config: Partial<RoutingConfig> = {}) {
        // Merge with defaults for customer-friendly API
        this.config = {
            ...DEFAULT_ROUTING_CONFIG,
            ...config
        };

        // Normalize weights if user provided partial weights
        if (config.cacheWeight !== undefined ||
            config.loadWeight !== undefined ||
            config.latencyWeight !== undefined) {
            this.normalizeWeights();
        }

        this.clusterState = new Map();
        this.outcomes = [];
        this.routingHistory = new Map();
    }

    /**
     * Update node state (called on heartbeat/CRDT sync).
     */
    updateNodeState(nodeState: NodeState): void {
        this.clusterState.set(nodeState.nodeId, nodeState);
    }

    /**
     * Remove node from cluster.
     */
    removeNode(nodeId: string): void {
        this.clusterState.delete(nodeId);
    }

    /**
     * NOVEL: Route an inference request.
     */
    route(request: InferenceRequest): RoutingDecision {
        // Filter healthy nodes
        const healthyNodes = Array.from(this.clusterState.values())
            .filter(node => node.isHealthy && node.currentLoad < 1.0);

        if (healthyNodes.length === 0) {
            throw new Error('No healthy nodes available');
        }

        if (healthyNodes.length < this.config.minHealthyNodes) {
            console.warn(`Only ${healthyNodes.length} healthy nodes, below minimum ${this.config.minHealthyNodes}`);
        }

        // Score each node
        let bestNode: NodeState | null = null;
        let bestScore = -Infinity;
        let bestScores = {
            cacheScore: 0,
            loadScore: 0,
            latencyScore: 0,
            compositeScore: 0,
        };

        for (const node of healthyNodes) {
            const scores = computeRoutingScore(request, node, this.config);

            if (scores.compositeScore > bestScore) {
                bestScore = scores.compositeScore;
                bestNode = node;
                bestScores = scores;
            }
        }

        if (!bestNode) {
            throw new Error('Failed to select node');
        }

        const decision: RoutingDecision = {
            targetNode: bestNode.nodeId,
            predictedCacheHitRatio: predictCacheHitRatio(request, bestNode, this.config),
            loadScore: bestScores.loadScore,
            latencyScore: bestScores.latencyScore,
            cacheScore: bestScores.cacheScore,
            compositeScore: bestScores.compositeScore,
            routedAt: Date.now(),
        };

        // Store for learning
        this.routingHistory.set(request.requestId, decision);

        return decision;
    }

    /**
     * NOVEL: Record routing outcome for adaptive learning.
     */
    recordOutcome(outcome: RoutingOutcome): void {
        this.outcomes.push(outcome);

        // Limit history size
        if (this.outcomes.length > 10000) {
            this.outcomes = this.outcomes.slice(-5000);
        }

        // Periodically update weights
        if (this.config.enableAdaptiveLearning && this.outcomes.length % 100 === 0) {
            this.updateWeights();
        }
    }

    /**
     * NOVEL: Update routing weights based on outcomes.
     */
    private updateWeights(): void {
        const recentOutcomes = this.outcomes.slice(-500);

        if (recentOutcomes.length < 50) {
            return; // Not enough data
        }

        // Compute prediction accuracy for cache hits
        let cacheError = 0;
        for (const outcome of recentOutcomes) {
            cacheError += Math.abs(outcome.predictedCacheHit - outcome.actualCacheHit);
        }
        const avgCacheError = cacheError / recentOutcomes.length;

        // Adjust cache weight based on prediction accuracy
        if (avgCacheError < 0.1) {
            // Good predictions - increase weight
            this.config.cacheWeight = Math.min(
                0.8,
                this.config.cacheWeight + this.config.learningRate
            );
        } else if (avgCacheError > 0.3) {
            // Poor predictions - decrease weight
            this.config.cacheWeight = Math.max(
                0.1,
                this.config.cacheWeight - this.config.learningRate
            );
        }

        // Normalize weights
        this.normalizeWeights();
    }

    /**
     * Normalize weights to sum to 1.
     */
    private normalizeWeights(): void {
        const total = this.config.cacheWeight + this.config.loadWeight + this.config.latencyWeight;

        this.config.cacheWeight /= total;
        this.config.loadWeight /= total;
        this.config.latencyWeight /= total;
    }

    /**
     * Get routing statistics.
     */
    getStats(): {
        totalRouted: number;
        avgPredictedCacheHit: number;
        avgActualCacheHit: number;
        predictionAccuracy: number;
        currentWeights: { cache: number; load: number; latency: number };
    } {
        const recentOutcomes = this.outcomes.slice(-100);

        let totalPredicted = 0;
        let totalActual = 0;

        for (const outcome of recentOutcomes) {
            totalPredicted += outcome.predictedCacheHit;
            totalActual += outcome.actualCacheHit;
        }

        const avgPredicted = recentOutcomes.length > 0 ? totalPredicted / recentOutcomes.length : 0;
        const avgActual = recentOutcomes.length > 0 ? totalActual / recentOutcomes.length : 0;

        // Prediction accuracy (1 - normalized error)
        const predictionAccuracy = avgPredicted > 0
            ? Math.max(0, 1 - Math.abs(avgPredicted - avgActual) / avgPredicted)
            : 0;

        return {
            totalRouted: this.routingHistory.size,
            avgPredictedCacheHit: avgPredicted,
            avgActualCacheHit: avgActual,
            predictionAccuracy,
            currentWeights: {
                cache: this.config.cacheWeight,
                load: this.config.loadWeight,
                latency: this.config.latencyWeight,
            },
        };
    }

    /**
     * Get cluster overview.
     */
    getClusterOverview(): {
        totalNodes: number;
        healthyNodes: number;
        avgLoad: number;
        totalCacheEntries: number;
    } {
        const nodes = Array.from(this.clusterState.values());
        const healthyNodes = nodes.filter(n => n.isHealthy);

        const avgLoad = nodes.length > 0
            ? nodes.reduce((sum, n) => sum + n.currentLoad, 0) / nodes.length
            : 0;

        const totalEntries = nodes.reduce(
            (sum, n) => sum + n.kvCacheState.entries.size,
            0
        );

        return {
            totalNodes: nodes.length,
            healthyNodes: healthyNodes.length,
            avgLoad,
            totalCacheEntries: totalEntries,
        };
    }

    /**
     * Update configuration.
     */
    updateConfig(config: Partial<RoutingConfig>): void {
        this.config = { ...this.config, ...config };
        this.normalizeWeights();
    }

    /**
     * Get current configuration.
     */
    getConfig(): RoutingConfig {
        return { ...this.config };
    }
}

// ============================================================================
// BATCH ROUTING
// ============================================================================

/**
 * NOVEL: Route multiple requests optimally.
 * 
 * Considers cross-request effects (e.g., routing similar prompts to same node).
 */
export function routeBatch(
    router: CacheAwareRouter,
    requests: InferenceRequest[]
): Map<string, RoutingDecision> {
    const decisions = new Map<string, RoutingDecision>();

    // Sort by priority (highest first)
    const sorted = [...requests].sort((a, b) => b.priority - a.priority);

    // Group by similar prefixes
    const groups = groupByPrefix(sorted, 32); // Group by first 32 tokens

    for (const group of groups) {
        if (group.length === 1) {
            // Single request - normal routing
            decisions.set(group[0].requestId, router.route(group[0]));
        } else {
            // Multiple similar requests - route to same node for cache efficiency
            const representative = group[0];
            const decision = router.route(representative);

            for (const request of group) {
                decisions.set(request.requestId, {
                    ...decision,
                    // Adjust predicted cache hit for subsequent requests (they benefit from first)
                    predictedCacheHitRatio: request === representative
                        ? decision.predictedCacheHitRatio
                        : Math.min(1, decision.predictedCacheHitRatio + 0.3),
                });
            }
        }
    }

    return decisions;
}

/**
 * Group requests by common prefix.
 */
function groupByPrefix(
    requests: InferenceRequest[],
    prefixLength: number
): InferenceRequest[][] {
    const groups = new Map<string, InferenceRequest[]>();

    for (const request of requests) {
        const prefix = request.inputTokens.slice(0, prefixLength).join(',');
        const group = groups.get(prefix) ?? [];
        group.push(request);
        groups.set(prefix, group);
    }

    return Array.from(groups.values());
}

// ============================================================================
// EXPORTS
// ============================================================================

// Exports are done inline
