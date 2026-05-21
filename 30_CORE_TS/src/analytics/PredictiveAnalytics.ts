/**
 * KAIRON - Predictive Analytics Engine
 * Time-series forecasting and predictive modeling for CRDT operations
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * PATENT PENDING - Predictive analytics for distributed databases
 */

import { State } from '../types';
import { ObservabilitySystem } from '../monitoring/Observability';

export interface TimeSeriesData {
    timestamp: number;
    value: number;
}

export interface Forecast {
    timestamp: number;
    predicted: number;
    confidence: number; // 0-1
    lower: number; // Lower bound of confidence interval
    upper: number; // Upper bound of confidence interval
}

export interface UsagePattern {
    hourOfDay: number; // 0-23
    dayOfWeek: number; // 0-6
    avgLoad: number;
    peakLoad: number;
}

export interface CapacityForecast {
    metric: 'cpu' | 'memory' | 'storage' | 'bandwidth';
    currentUsage: number;
    forecastedUsage: number;
    threshold: number;
    daysUntilCapacity: number;
    recommendation: string;
}

/**
 * Predictive analytics for capacity planning and performance forecasting
 */
export class PredictiveAnalyticsEngine {
    private observability: ObservabilitySystem;
    private timeSeriesData: Map<string, TimeSeriesData[]> = new Map();
    private usagePatterns: Map<number, UsagePattern> = new Map();

    constructor(observability: ObservabilitySystem) {
        this.observability = observability;
        // Start data collection
        this.startDataCollection();
    }

    /**
     * Forecast future values using exponential smoothing
     */
    async forecast(
        metricName: string,
        horizonHours: number = 24
    ): Promise<Forecast[]> {
        const history = this.timeSeriesData.get(metricName) || [];

        if (history.length < 10) {
            throw new Error('Insufficient data for forecasting');
        }

        const forecasts: Forecast[] = [];
        const alpha = 0.3; // Smoothing factor
        const beta = 0.1; // Trend factor

        // Initialize level and trend
        let level = history[0].value;
        let trend = 0;

        // Calculate level and trend from history
        for (let i = 1; i < history.length; i++) {
            const prevLevel = level;
            level = alpha * history[i].value + (1 - alpha) * (level + trend);
            trend = beta * (level - prevLevel) + (1 - beta) * trend;
        }

        // Generate forecasts
        const lastTimestamp = history[history.length - 1].timestamp;
        const interval = 3600000; // 1 hour in ms

        for (let h = 1; h <= horizonHours; h++) {
            const forecast = level + h * trend;
            const confidence = Math.max(0, 1 - (h / horizonHours) * 0.5); // Decreases with horizon
            const margin = forecast * (1 - confidence) * 2;

            forecasts.push({
                timestamp: lastTimestamp + h * interval,
                predicted: forecast,
                confidence,
                lower: Math.max(0, forecast - margin),
                upper: forecast + margin
            });
        }

        return forecasts;
    }

    /**
     * Detect usage patterns (hourly, daily, weekly)
     */
    async detectPatterns(metricName: string): Promise<UsagePattern[]> {
        const history = this.timeSeriesData.get(metricName) || [];
        const patterns: Map<number, { total: number; count: number; peak: number }> = new Map();

        for (const dataPoint of history) {
            const date = new Date(dataPoint.timestamp);
            const hourOfDay = date.getHours();
            const dayOfWeek = date.getDay();
            const key = hourOfDay * 10 + dayOfWeek;

            if (!patterns.has(key)) {
                patterns.set(key, { total: 0, count: 0, peak: 0 });
            }

            const pattern = patterns.get(key)!;
            pattern.total += dataPoint.value;
            pattern.count++;
            pattern.peak = Math.max(pattern.peak, dataPoint.value);
        }

        return Array.from(patterns.entries()).map(([key, stats]) => ({
            hourOfDay: Math.floor(key / 10),
            dayOfWeek: key % 10,
            avgLoad: stats.total / stats.count,
            peakLoad: stats.peak
        }));
    }

    /**
     * Predict when capacity will be reached
     */
    async predictCapacity(): Promise<CapacityForecast[]> {
        const forecasts: CapacityForecast[] = [];

        // CPU capacity
        const cpuForecast = await this.forecastCapacity('cpu.usage', 90);
        forecasts.push(cpuForecast);

        // Memory capacity
        const memForecast = await this.forecastCapacity('memory.usage', 90);
        forecasts.push(memForecast);

        // Storage capacity
        const storageForecast = await this.forecastCapacity('storage.usage', 80);
        forecasts.push(storageForecast);

        return forecasts;
    }

    /**
     * Predict anomalies before they occur
     */
    async predictAnomalies(metricName: string): Promise<Array<{
        timestamp: number;
        anomalyProbability: number;
        reason: string;
    }>> {
        const forecasts = await this.forecast(metricName, 24);
        const patterns = await this.detectPatterns(metricName);
        const anomalies: Array<{ timestamp: number; anomalyProbability: number; reason: string }> = [];

        for (const forecast of forecasts) {
            const date = new Date(forecast.timestamp);
            const hourOfDay = date.getHours();
            const dayOfWeek = date.getDay();

            // Find matching pattern
            const pattern = patterns.find(
                p => p.hourOfDay === hourOfDay && p.dayOfWeek === dayOfWeek
            );

            if (pattern) {
                // Check if forecast deviates significantly from pattern
                const deviation = Math.abs(forecast.predicted - pattern.avgLoad) / pattern.avgLoad;

                if (deviation > 0.5) { // 50% deviation
                    anomalies.push({
                        timestamp: forecast.timestamp,
                        anomalyProbability: Math.min(1, deviation),
                        reason: `Forecast (${forecast.predicted.toFixed(0)}) deviates ${(deviation * 100).toFixed(0)}% from typical pattern (${pattern.avgLoad.toFixed(0)})`
                    });
                }
            }
        }

        return anomalies;
    }

    /**
     * Recommend scaling actions based on predictions
     */
    async recommendScaling(): Promise<Array<{
        action: 'scale_up' | 'scale_down' | 'no_action';
        reason: string;
        urgency: 'low' | 'medium' | 'high';
        estimatedSavings?: number;
    }>> {
        const recommendations: Array<{
            action: 'scale_up' | 'scale_down' | 'no_action';
            reason: string;
            urgency: 'low' | 'medium' | 'high';
            estimatedSavings?: number;
        }> = [];

        const capacityForecasts = await this.predictCapacity();

        for (const forecast of capacityForecasts) {
            if (forecast.daysUntilCapacity <= 7) {
                recommendations.push({
                    action: 'scale_up',
                    reason: `${forecast.metric} will reach capacity in ${forecast.daysUntilCapacity} days`,
                    urgency: forecast.daysUntilCapacity <= 2 ? 'high' : 'medium'
                });
            } else if (forecast.currentUsage < forecast.threshold * 0.5) {
                // Under-utilized
                const savings = (forecast.threshold - forecast.currentUsage) * 0.1; // Rough estimate
                recommendations.push({
                    action: 'scale_down',
                    reason: `${forecast.metric} is only ${(forecast.currentUsage / forecast.threshold * 100).toFixed(0)}% utilized`,
                    urgency: 'low',
                    estimatedSavings: savings
                });
            }
        }

        return recommendations;
    }

    // Private methods

    private async forecastCapacity(
        metricName: string,
        threshold: number
    ): Promise<CapacityForecast> {
        const forecasts = await this.forecast(metricName, 168); // 7 days
        const history = this.timeSeriesData.get(metricName) || [];
        const currentUsage = history.length > 0 ? history[history.length - 1].value : 0;

        // Find when forecast exceeds threshold
        let daysUntilCapacity = Infinity;
        for (let i = 0; i < forecasts.length; i++) {
            if (forecasts[i].predicted >= threshold) {
                daysUntilCapacity = i / 24; // Convert hours to days
                break;
            }
        }

        const metricType = metricName.split('.')[0] as 'cpu' | 'memory' | 'storage' | 'bandwidth';

        let recommendation = 'Monitor usage';
        if (daysUntilCapacity < 7) {
            recommendation = `Scale ${metricType} within ${Math.ceil(daysUntilCapacity)} days`;
        } else if (currentUsage < threshold * 0.5) {
            recommendation = `Consider scaling down ${metricType} to reduce costs`;
        }

        return {
            metric: metricType,
            currentUsage,
            forecastedUsage: forecasts[forecasts.length - 1]?.predicted || currentUsage,
            threshold,
            daysUntilCapacity: daysUntilCapacity === Infinity ? -1 : daysUntilCapacity,
            recommendation
        };
    }

    private startDataCollection(): void {
        setInterval(() => {
            this.collectMetrics();
        }, 60000); // Every minute
    }

    private collectMetrics(): void {
        // Collect CPU usage
        const cpuUsage = process.cpuUsage();
        const cpuPercent = ((cpuUsage.user + cpuUsage.system) / 1000000) * 100;
        this.recordTimeSeries('cpu.usage', cpuPercent);

        // Collect memory usage
        const memUsage = process.memoryUsage();
        const memPercent = (memUsage.heapUsed / memUsage.heapTotal) * 100;
        this.recordTimeSeries('memory.usage', memPercent);

        // Collect from observability system
        const writeLatency = this.observability.metrics.getStats('write.duration');
        if (writeLatency.count > 0) {
            this.recordTimeSeries('write.latency', writeLatency.p95);
        }

        const readLatency = this.observability.metrics.getStats('read.duration');
        if (readLatency.count > 0) {
            this.recordTimeSeries('read.latency', readLatency.p95);
        }
    }

    private recordTimeSeries(metric: string, value: number): void {
        if (!this.timeSeriesData.has(metric)) {
            this.timeSeriesData.set(metric, []);
        }

        const series = this.timeSeriesData.get(metric)!;
        series.push({ timestamp: Date.now(), value });

        // Keep only last 7 days
        const cutoff = Date.now() - 7 * 24 * 60 * 60 * 1000;
        const filtered = series.filter(d => d.timestamp > cutoff);
        this.timeSeriesData.set(metric, filtered);
    }

    /**
     * Get analytics summary
     */
    getStats(): {
        metricsTracked: number;
        dataPoints: number;
        oldestData: number;
        patternsDetected: number;
    } {
        let totalDataPoints = 0;
        let oldestTimestamp = Date.now();

        for (const series of this.timeSeriesData.values()) {
            totalDataPoints += series.length;
            if (series.length > 0) {
                oldestTimestamp = Math.min(oldestTimestamp, series[0].timestamp);
            }
        }

        return {
            metricsTracked: this.timeSeriesData.size,
            dataPoints: totalDataPoints,
            oldestData: oldestTimestamp,
            patternsDetected: this.usagePatterns.size
        };
    }
}

export default PredictiveAnalyticsEngine;
