/**
 * KAIRON Core - Syntriass Intelligence Graph Types
 * Node, edge, and propagation types for the threat intelligence network
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { HLC } from '../types';
import { ThreatClassification } from '../zkml/types';

/**
 * Node types in the intelligence graph
 */
export enum NodeType {
    /** Smart contract */
    CONTRACT = 'CONTRACT',
    /** External owned account (EOA) */
    ADDRESS = 'ADDRESS',
    /** Transaction cluster */
    TRANSACTION_CLUSTER = 'TRANSACTION_CLUSTER',
    /** Protocol or DeFi project */
    PROTOCOL = 'PROTOCOL',
    /** Token contract */
    TOKEN = 'TOKEN',
    /** Liquidity pool */
    LIQUIDITY_POOL = 'LIQUIDITY_POOL'
}

/**
 * Relationship types between nodes
 */
export enum EdgeType {
    /** A deployed B */
    DEPLOYED_BY = 'DEPLOYED_BY',
    /** A calls B */
    CALLS = 'CALLS',
    /** A sends funds to B */
    FUNDS_TO = 'FUNDS_TO',
    /** A receives funds from B */
    FUNDS_FROM = 'FUNDS_FROM',
    /** A delegates to B */
    DELEGATES_TO = 'DELEGATES_TO',
    /** A is part of protocol B */
    PART_OF = 'PART_OF',
    /** A interacts frequently with B */
    INTERACTS_WITH = 'INTERACTS_WITH',
    /** A provides liquidity to B */
    PROVIDES_LIQUIDITY = 'PROVIDES_LIQUIDITY',
    /** A and B share same deployer */
    SAME_DEPLOYER = 'SAME_DEPLOYER'
}

/**
 * Confidence level for threat assessments
 */
export enum ConfidenceLevel {
    VERY_LOW = 'VERY_LOW',
    LOW = 'LOW',
    MEDIUM = 'MEDIUM',
    HIGH = 'HIGH',
    VERIFIED = 'VERIFIED'
}

/**
 * Node attributes in the graph
 */
export interface NodeAttributes {
    /** Unique identifier (e.g., address) */
    id: string;
    /** Node type */
    type: NodeType;
    /** Current threat score (0-1) */
    threatScore: number;
    /** Threat classification */
    classification: ThreatClassification;
    /** Confidence in the assessment */
    confidence: ConfidenceLevel;
    /** ID of the prover who assessed this node */
    sourceProverId?: string;
    /** Associated proof ID */
    proofId?: string;
    /** Last update timestamp */
    lastUpdated: number;
    /** HLC for causal ordering */
    hlc: HLC;
    /** Custom metadata */
    metadata: Map<string, any>;
}

/**
 * Edge attributes in the graph
 */
export interface EdgeAttributes {
    /** Source node ID */
    sourceId: string;
    /** Target node ID */
    targetId: string;
    /** Relationship type */
    type: EdgeType;
    /** Edge weight (0-1, indicates relationship strength) */
    weight: number;
    /** Transaction count on this edge */
    transactionCount: number;
    /** Total value transferred (in wei/smallest unit) */
    totalValue: bigint;
    /** First interaction timestamp */
    firstSeen: number;
    /** Last interaction timestamp */
    lastSeen: number;
    /** Is this a suspicious edge? */
    suspicious: boolean;
}

/**
 * Propagation rule for threat score spreading
 */
export interface PropagationRule {
    /** Edge type this rule applies to */
    edgeType: EdgeType;
    /** Propagation factor (how much threat propagates) */
    factor: number;
    /** Direction: forward, backward, or both */
    direction: 'forward' | 'backward' | 'both';
    /** Maximum hops for propagation */
    maxHops: number;
    /** Decay per hop */
    decayPerHop: number;
}

/**
 * Default propagation rules based on PoEMC spec
 */
export const DEFAULT_PROPAGATION_RULES: PropagationRule[] = [
    { edgeType: EdgeType.DEPLOYED_BY, factor: 0.8, direction: 'backward', maxHops: 1, decayPerHop: 0 },
    { edgeType: EdgeType.CALLS, factor: 0.3, direction: 'forward', maxHops: 3, decayPerHop: 0.5 },
    { edgeType: EdgeType.FUNDS_TO, factor: 0.4, direction: 'both', maxHops: 2, decayPerHop: 0.4 },
    { edgeType: EdgeType.INTERACTS_WITH, factor: 0.2, direction: 'both', maxHops: 2, decayPerHop: 0.5 },
    { edgeType: EdgeType.SAME_DEPLOYER, factor: 0.6, direction: 'both', maxHops: 1, decayPerHop: 0 },
    { edgeType: EdgeType.DELEGATES_TO, factor: 0.5, direction: 'forward', maxHops: 2, decayPerHop: 0.3 },
    { edgeType: EdgeType.PROVIDES_LIQUIDITY, factor: 0.25, direction: 'both', maxHops: 2, decayPerHop: 0.4 }
];

/**
 * Graph statistics
 */
export interface GraphStats {
    nodeCount: number;
    edgeCount: number;
    nodesByType: Map<NodeType, number>;
    edgesByType: Map<EdgeType, number>;
    averageThreatScore: number;
    highRiskNodeCount: number;
    lastPropagationTime?: number;
}

/**
 * Alert triggered by threat detection
 */
export interface ThreatAlert {
    id: string;
    nodeId: string;
    previousScore: number;
    newScore: number;
    classification: ThreatClassification;
    triggeredAt: number;
    reason: string;
    relatedNodes: string[];
}

/**
 * Graph export formats
 */
export enum ExportFormat {
    JSON = 'JSON',
    GRAPHML = 'GRAPHML',
    DOT = 'DOT',
    CYTOSCAPE = 'CYTOSCAPE'
}
