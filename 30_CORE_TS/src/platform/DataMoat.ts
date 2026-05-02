/**
 * KAIRON - Data Moat Platform
 * Creates proprietary data advantages and insights
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';

export interface DataInsight {
    id: string;
    type: InsightType;
    category: string;
    value: number;
    confidence: number;
    description: string;
    timestamp: number;
    sourceNodes: string[];
}

export type InsightType = 
    | 'pattern' 
    | 'anomaly' 
    | 'trend' 
    | 'prediction' 
    | 'optimization' 
    | 'security';

export interface DataMoatMetrics {
    totalDataPoints: number;
    uniquePatterns: number;
    insightsGenerated: number;
    predictiveAccuracy: number;
    dataValue: number; // Monetary value of data
    competitiveAdvantage: number; // 0-100 score
}

export interface Pattern {
    id: string;
    pattern: string;
    frequency: number;
    confidence: number;
    firstSeen: number;
    lastSeen: number;
    nodes: string[];
}

export class DataMoatPlatform {
    private insights: Map<string, DataInsight>;
    private patterns: Map<string, Pattern>;
    private dataPoints: Map<string, any[]>;
    private metrics: DataMoatMetrics;
    private nodes: Map<string, HardenedKaironNode>;

    constructor() {
        this.insights = new Map();
        this.patterns = new Map();
        this.dataPoints = new Map();
        this.nodes = new Map();
        this.metrics = {
            totalDataPoints: 0,
            uniquePatterns: 0,
            insightsGenerated: 0,
            predictiveAccuracy: 0,
            dataValue: 0,
            competitiveAdvantage: 0
        };
    }

    /**
     * Register a node for data collection
     */
    registerNode(nodeId: string, node: HardenedKaironNode): void {
        this.nodes.set(nodeId, node);
    }

    /**
     * Collect data point from node
     */
    collectDataPoint(nodeId: string, category: string, data: any): void {
        if (!this.dataPoints.has(category)) {
            this.dataPoints.set(category, []);
        }

        const dataPoint = {
            nodeId,
            category,
            data,
            timestamp: Date.now()
        };

        this.dataPoints.get(category)!.push(dataPoint);
        this.metrics.totalDataPoints++;

        // Analyze for patterns
        this.analyzePatterns(category);
        
        // Generate insights
        this.generateInsights(category);

        this.updateMetrics();
    }

    /**
     * Analyze patterns in data
     */
    private analyzePatterns(category: string): void {
        const dataPoints = this.dataPoints.get(category) || [];
        if (dataPoints.length < 10) {
            return; // Need minimum data points
        }

        // Simple pattern detection (would use ML in production)
        const patternKey = this.detectPattern(dataPoints);
        
        if (patternKey) {
            if (!this.patterns.has(patternKey)) {
                const pattern: Pattern = {
                    id: `pattern_${Date.now()}`,
                    pattern: patternKey,
                    frequency: 1,
                    confidence: 0.5,
                    firstSeen: Date.now(),
                    lastSeen: Date.now(),
                    nodes: [dataPoints[dataPoints.length - 1].nodeId]
                };
                this.patterns.set(patternKey, pattern);
                this.metrics.uniquePatterns++;
            } else {
                const pattern = this.patterns.get(patternKey)!;
                pattern.frequency++;
                pattern.lastSeen = Date.now();
                pattern.confidence = Math.min(1, pattern.frequency / 100);
                if (!pattern.nodes.includes(dataPoints[dataPoints.length - 1].nodeId)) {
                    pattern.nodes.push(dataPoints[dataPoints.length - 1].nodeId);
                }
            }
        }
    }

    /**
     * Detect pattern in data (simplified)
     */
    private detectPattern(dataPoints: any[]): string | null {
        // Simplified pattern detection
        // In production, would use ML/statistical analysis
        if (dataPoints.length < 3) {
            return null;
        }

        // Check for trends
        const values = dataPoints.map(dp => typeof dp.data === 'number' ? dp.data : 0);
        const trend = this.calculateTrend(values);
        
        if (Math.abs(trend) > 0.1) {
            return `trend_${trend > 0 ? 'up' : 'down'}`;
        }

        return null;
    }

    /**
     * Calculate trend in values
     */
    private calculateTrend(values: number[]): number {
        if (values.length < 2) {
            return 0;
        }

        const firstHalf = values.slice(0, Math.floor(values.length / 2));
        const secondHalf = values.slice(Math.floor(values.length / 2));
        
        const firstAvg = firstHalf.reduce((a, b) => a + b, 0) / firstHalf.length;
        const secondAvg = secondHalf.reduce((a, b) => a + b, 0) / secondHalf.length;
        
        return (secondAvg - firstAvg) / (firstAvg || 1);
    }

    /**
     * Generate insights from data
     */
    private generateInsights(category: string): void {
        const dataPoints = this.dataPoints.get(category) || [];
        if (dataPoints.length < 5) {
            return;
        }

        // Generate various types of insights
        const insights: DataInsight[] = [];

        // Pattern insights
        for (const pattern of this.patterns.values()) {
            if (pattern.confidence > 0.7) {
                insights.push({
                    id: `insight_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
                    type: 'pattern',
                    category,
                    value: pattern.frequency * pattern.confidence,
                    confidence: pattern.confidence,
                    description: `Pattern detected: ${pattern.pattern} (frequency: ${pattern.frequency})`,
                    timestamp: Date.now(),
                    sourceNodes: pattern.nodes
                });
            }
        }

        // Trend insights
        const values = dataPoints.map(dp => typeof dp.data === 'number' ? dp.data : 0);
        const trend = this.calculateTrend(values);
        if (Math.abs(trend) > 0.2) {
            insights.push({
                id: `insight_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
                type: 'trend',
                category,
                value: Math.abs(trend) * 100,
                confidence: 0.8,
                description: `Trend detected: ${trend > 0 ? 'increasing' : 'decreasing'} by ${(Math.abs(trend) * 100).toFixed(1)}%`,
                timestamp: Date.now(),
                sourceNodes: Array.from(new Set(dataPoints.map(dp => dp.nodeId)))
            });
        }

        // Store insights
        for (const insight of insights) {
            this.insights.set(insight.id, insight);
            this.metrics.insightsGenerated++;
        }
    }

    /**
     * Get insights for a category
     */
    getInsights(category?: string, type?: InsightType): DataInsight[] {
        let results = Array.from(this.insights.values());

        if (category) {
            results = results.filter(i => i.category === category);
        }

        if (type) {
            results = results.filter(i => i.type === type);
        }

        // Sort by value and confidence
        return results.sort((a, b) => {
            const scoreA = a.value * a.confidence;
            const scoreB = b.value * b.confidence;
            return scoreB - scoreA;
        });
    }

    /**
     * Get predictive insights
     */
    getPredictions(category: string): DataInsight[] {
        const predictions = this.getInsights(category, 'prediction');
        
        // Filter by confidence
        return predictions.filter(p => p.confidence > 0.7);
    }

    /**
     * Calculate data value
     */
    private calculateDataValue(): number {
        // Value = insights * patterns * data points
        const insightValue = this.metrics.insightsGenerated * 10;
        const patternValue = this.metrics.uniquePatterns * 100;
        const dataPointValue = this.metrics.totalDataPoints * 0.1;
        
        return insightValue + patternValue + dataPointValue;
    }

    /**
     * Calculate competitive advantage score
     */
    private calculateCompetitiveAdvantage(): number {
        // Advantage = data value + unique patterns + predictive accuracy
        const dataValueScore = Math.min(40, this.metrics.dataValue / 1000);
        const patternScore = Math.min(30, this.metrics.uniquePatterns / 10);
        const accuracyScore = Math.min(30, this.metrics.predictiveAccuracy * 30);
        
        return dataValueScore + patternScore + accuracyScore;
    }

    /**
     * Update metrics
     */
    private updateMetrics(): void {
        this.metrics.dataValue = this.calculateDataValue();
        this.metrics.competitiveAdvantage = this.calculateCompetitiveAdvantage();
    }

    /**
     * Get data moat metrics
     */
    getMetrics(): DataMoatMetrics {
        return { ...this.metrics };
    }

    /**
     * Get patterns
     */
    getPatterns(): Pattern[] {
        return Array.from(this.patterns.values())
            .sort((a, b) => b.frequency - a.frequency);
    }

    /**
     * Export insights (for competitive advantage)
     */
    exportInsights(): {
        insights: DataInsight[];
        patterns: Pattern[];
        metrics: DataMoatMetrics;
    } {
        return {
            insights: Array.from(this.insights.values()),
            patterns: Array.from(this.patterns.values()),
            metrics: { ...this.metrics }
        };
    }
}




















