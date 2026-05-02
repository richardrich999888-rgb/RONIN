/**
 * KAIRON Core - GraphEdge
 * Edge entity in the Syntriass Intelligence Graph
 * 
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { EdgeType, EdgeAttributes } from './types';

/**
 * GraphEdge - Represents a relationship in the threat intelligence graph
 */
export class GraphEdge implements EdgeAttributes {
    readonly sourceId: string;
    readonly targetId: string;
    readonly type: EdgeType;

    private _weight: number;
    private _transactionCount: number;
    private _totalValue: bigint;
    private _firstSeen: number;
    private _lastSeen: number;
    private _suspicious: boolean;

    constructor(
        sourceId: string,
        targetId: string,
        type: EdgeType,
        weight: number = 1.0
    ) {
        this.sourceId = sourceId;
        this.targetId = targetId;
        this.type = type;
        this._weight = Math.max(0, Math.min(1, weight));
        this._transactionCount = 0;
        this._totalValue = BigInt(0);
        this._firstSeen = Date.now();
        this._lastSeen = Date.now();
        this._suspicious = false;
    }

    // --- Getters ---

    get weight(): number { return this._weight; }
    get transactionCount(): number { return this._transactionCount; }
    get totalValue(): bigint { return this._totalValue; }
    get firstSeen(): number { return this._firstSeen; }
    get lastSeen(): number { return this._lastSeen; }
    get suspicious(): boolean { return this._suspicious; }

    /**
     * Unique edge ID
     */
    get id(): string {
        return `${this.sourceId}->${this.targetId}:${this.type}`;
    }

    // --- State Updates ---

    /**
     * Record a transaction on this edge
     */
    recordTransaction(value: bigint = BigInt(0)): void {
        this._transactionCount++;
        this._totalValue += value;
        this._lastSeen = Date.now();
    }

    /**
     * Update edge weight
     */
    updateWeight(weight: number): void {
        this._weight = Math.max(0, Math.min(1, weight));
    }

    /**
     * Mark edge as suspicious
     */
    markSuspicious(reason?: string): void {
        this._suspicious = true;
    }

    /**
     * Clear suspicious flag
     */
    clearSuspicious(): void {
        this._suspicious = false;
    }

    /**
     * Get edge age in milliseconds
     */
    getAge(): number {
        return Date.now() - this._firstSeen;
    }

    /**
     * Get time since last activity
     */
    getIdleTime(): number {
        return Date.now() - this._lastSeen;
    }

    /**
     * Check if edge is recently active
     */
    isRecentlyActive(thresholdMs: number = 24 * 60 * 60 * 1000): boolean {
        return this.getIdleTime() < thresholdMs;
    }

    /**
     * Calculate effective weight for propagation
     * Takes into account recency and transaction count
     */
    getEffectiveWeight(): number {
        // Recent activity increases effective weight
        const recencyFactor = this.isRecentlyActive() ? 1.0 : 0.5;

        // More transactions = stronger relationship
        const txFactor = Math.min(1.0, Math.log10(this._transactionCount + 1) / 2);

        return this._weight * recencyFactor * (0.5 + 0.5 * txFactor);
    }

    /**
     * Serialize to JSON
     */
    toJSON(): object {
        return {
            sourceId: this.sourceId,
            targetId: this.targetId,
            type: this.type,
            weight: this._weight,
            transactionCount: this._transactionCount,
            totalValue: this._totalValue.toString(),
            firstSeen: this._firstSeen,
            lastSeen: this._lastSeen,
            suspicious: this._suspicious
        };
    }

    /**
     * Create from JSON
     */
    static fromJSON(json: any): GraphEdge {
        const edge = new GraphEdge(json.sourceId, json.targetId, json.type, json.weight);
        edge._transactionCount = json.transactionCount;
        edge._totalValue = BigInt(json.totalValue);
        edge._firstSeen = json.firstSeen;
        edge._lastSeen = json.lastSeen;
        edge._suspicious = json.suspicious;
        return edge;
    }
}
