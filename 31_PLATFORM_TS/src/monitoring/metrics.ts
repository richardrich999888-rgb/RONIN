/**
 * KAIRON Platform - Metrics Collection
 * Prometheus-compatible metrics
 */

import { Metric } from '../types';
import * as promClient from 'prom-client';

export class MetricsCollector {
    private registry: promClient.Registry;
    private counters: Map<string, promClient.Counter> = new Map();
    private histograms: Map<string, promClient.Histogram> = new Map();
    private gauges: Map<string, promClient.Gauge> = new Map();
    private counterLabelNames: Map<string, string[]> = new Map();
    private histogramLabelNames: Map<string, string[]> = new Map();
    private gaugeLabelNames: Map<string, string[]> = new Map();

    constructor() {
        this.registry = new promClient.Registry();
        
        // Default metrics
        promClient.collectDefaultMetrics({ register: this.registry });
        
        // Initialize platform metrics
        this.initializeMetrics();
    }

    /**
     * Increment counter
     */
    incrementCounter(name: string, labels: Record<string, string> = {}): void {
        let counter = this.counters.get(name);
        if (!counter) {
            const labelNames = Object.keys(labels).length > 0 ? Object.keys(labels) : [];
            counter = new promClient.Counter({
                name: `kairon_${name}`,
                help: `Kairon ${name} counter`,
                labelNames: labelNames,
                registers: [this.registry],
            });
            this.counters.set(name, counter);
            this.counterLabelNames.set(name, labelNames);
        }
        // Always pass labels if counter was created with labelNames
        const labelNames = this.counterLabelNames.get(name) || [];
        if (labelNames.length > 0) {
            counter.inc(labels);
        } else {
            counter.inc();
        }
    }

    /**
     * Record histogram value
     */
    recordHistogram(name: string, value: number, labels: Record<string, string> = {}): void {
        let histogram = this.histograms.get(name);
        if (!histogram) {
            const labelNames = Object.keys(labels).length > 0 ? Object.keys(labels) : [];
            histogram = new promClient.Histogram({
                name: `kairon_${name}`,
                help: `Kairon ${name} histogram`,
                labelNames: labelNames,
                buckets: [0.1, 0.5, 1, 5, 10, 50, 100, 500, 1000, 5000],
                registers: [this.registry],
            });
            this.histograms.set(name, histogram);
            this.histogramLabelNames.set(name, labelNames);
        }
        // Always pass labels if histogram was created with labelNames
        const labelNames = this.histogramLabelNames.get(name) || [];
        if (labelNames.length > 0) {
            histogram.observe(labels, value);
        } else {
            histogram.observe(value);
        }
    }

    /**
     * Set gauge value
     */
    setGauge(name: string, value: number, labels: Record<string, string> = {}): void {
        let gauge = this.gauges.get(name);
        if (!gauge) {
            const labelNames = Object.keys(labels).length > 0 ? Object.keys(labels) : [];
            gauge = new promClient.Gauge({
                name: `kairon_${name}`,
                help: `Kairon ${name} gauge`,
                labelNames: labelNames,
                registers: [this.registry],
            });
            this.gauges.set(name, gauge);
            this.gaugeLabelNames.set(name, labelNames);
        }
        // Always pass labels if gauge was created with labelNames
        const labelNames = this.gaugeLabelNames.get(name) || [];
        if (labelNames.length > 0) {
            gauge.set(labels, value);
        } else {
            gauge.set(value);
        }
    }

    /**
     * Get metrics in Prometheus format
     */
    async getMetrics(): Promise<string> {
        return this.registry.metrics();
    }

    /**
     * Get metrics as JSON
     */
    async getMetricsJSON(): Promise<Metric[]> {
        const metrics: Metric[] = [];
        const timestamp = Date.now();

        // Collect counter metrics
        for (const [name, counter] of this.counters) {
            const values = await counter.get();
            for (const value of values.values) {
                metrics.push({
                    name: `kairon_${name}`,
                    value: value.value,
                    labels: value.labels as Record<string, string>,
                    timestamp,
                });
            }
        }

        // Collect histogram metrics
        for (const [name, histogram] of this.histograms) {
            const values = await histogram.get();
            for (const value of values.values) {
                metrics.push({
                    name: `kairon_${name}`,
                    value: value.value,
                    labels: value.labels as Record<string, string>,
                    timestamp,
                });
            }
        }

        // Collect gauge metrics
        for (const [name, gauge] of this.gauges) {
            const values = await gauge.get();
            for (const value of values.values) {
                metrics.push({
                    name: `kairon_${name}`,
                    value: value.value,
                    labels: value.labels as Record<string, string>,
                    timestamp,
                });
            }
        }

        return metrics;
    }

    /**
     * Reset all metrics
     */
    reset(): void {
        this.registry.resetMetrics();
        this.initializeMetrics();
    }

    private initializeMetrics(): void {
        // Platform metrics
        this.setGauge('platform_tenants', 0);
        this.setGauge('platform_active_connections', 0);
        this.setGauge('platform_storage_usage', 0);
        
        // Operation metrics
        this.incrementCounter('operations_total', {});
        this.recordHistogram('operation_duration', 0, {});
        
        // Sync metrics
        this.incrementCounter('sync_operations_total', {});
        this.recordHistogram('sync_latency', 0, {});
        
        // Error metrics
        this.incrementCounter('errors_total', { type: '' });
    }
}


