/**
 * KAIRON Core - GraphNode
 * Node entity in the Syntriass Intelligence Graph
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { HLC, createHLC } from '../types';
import { ThreatClassification } from '../zkml/types';
import { NodeType, NodeAttributes, ConfidenceLevel } from './types';

/**
 * GraphNode - Represents an entity in the threat intelligence graph
 */
export class GraphNode implements NodeAttributes {
    readonly id: string;
    readonly type: NodeType;

    private _threatScore: number;
    private _classification: ThreatClassification;
    private _confidence: ConfidenceLevel;
    private _sourceProverId?: string;
    private _proofId?: string;
    private _lastUpdated: number;
    private _hlc: HLC;
    private _metadata: Map<string, any>;

    constructor(
        id: string,
        type: NodeType,
        nodeId: string = 'sig-node'
    ) {
        this.id = id;
        this.type = type;
        this._threatScore = 0;
        this._classification = ThreatClassification.BENIGN;
        this._confidence = ConfidenceLevel.LOW;
        this._lastUpdated = Date.now();
        this._hlc = createHLC(nodeId);
        this._metadata = new Map();
    }

    // --- Getters ---

    get threatScore(): number { return this._threatScore; }
    get classification(): ThreatClassification { return this._classification; }
    get confidence(): ConfidenceLevel { return this._confidence; }
    get sourceProverId(): string | undefined { return this._sourceProverId; }
    get proofId(): string | undefined { return this._proofId; }
    get lastUpdated(): number { return this._lastUpdated; }
    get hlc(): HLC { return this._hlc; }
    get metadata(): Map<string, any> { return this._metadata; }

    // --- State Updates ---

    /**
     * Update threat score with new assessment
     */
    updateThreatScore(
        score: number,
        classification: ThreatClassification,
        confidence: ConfidenceLevel,
        proverId?: string,
        proofId?: string
    ): void {
        this._threatScore = Math.max(0, Math.min(1, score));
        this._classification = classification;
        this._confidence = confidence;
        this._sourceProverId = proverId;
        this._proofId = proofId;
        this._lastUpdated = Date.now();
        this._hlc = createHLC(this._hlc.nodeId, this._hlc);
    }

    /**
     * Apply propagated threat score from neighbor
     */
    applyPropagatedScore(propagatedScore: number, sourceNodeId: string): boolean {
        // Only increase score, never decrease from propagation
        if (propagatedScore <= this._threatScore) {
            return false;
        }

        const oldScore = this._threatScore;
        this._threatScore = propagatedScore;
        this._confidence = ConfidenceLevel.LOW; // Propagated scores are less confident
        this._lastUpdated = Date.now();
        this._hlc = createHLC(this._hlc.nodeId, this._hlc);

        // Store propagation source
        this._metadata.set('propagatedFrom', sourceNodeId);
        this._metadata.set('originalScore', oldScore);

        return true;
    }

    /**
     * Set metadata
     */
    setMetadata(key: string, value: any): void {
        this._metadata.set(key, value);
    }

    /**
     * Get metadata
     */
    getMetadata<T>(key: string): T | undefined {
        return this._metadata.get(key) as T | undefined;
    }

    /**
     * Check if node is high risk
     */
    isHighRisk(): boolean {
        return this._threatScore >= 0.7 ||
            this._classification === ThreatClassification.CRITICAL ||
            this._classification === ThreatClassification.MALICIOUS;
    }

    /**
     * Check if assessment is stale
     */
    isStale(maxAgeMs: number = 24 * 60 * 60 * 1000): boolean {
        return Date.now() - this._lastUpdated > maxAgeMs;
    }

    /**
     * Serialize to JSON
     */
    toJSON(): object {
        return {
            id: this.id,
            type: this.type,
            threatScore: this._threatScore,
            classification: this._classification,
            confidence: this._confidence,
            sourceProverId: this._sourceProverId,
            proofId: this._proofId,
            lastUpdated: this._lastUpdated,
            hlc: this._hlc,
            metadata: Object.fromEntries(this._metadata)
        };
    }

    /**
     * Create from JSON
     */
    static fromJSON(json: any): GraphNode {
        const node = new GraphNode(json.id, json.type);
        node._threatScore = json.threatScore;
        node._classification = json.classification;
        node._confidence = json.confidence;
        node._sourceProverId = json.sourceProverId;
        node._proofId = json.proofId;
        node._lastUpdated = json.lastUpdated;
        node._hlc = json.hlc;
        node._metadata = new Map(Object.entries(json.metadata || {}));
        return node;
    }
}
