/**
 * KAIRON - Advanced Observability System
 * Metrics, tracing, logging, and performance monitoring
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface Metric {
    name: string;
    value: number;
    timestamp: number;
    tags: Record<string, string>;
    type: 'counter' | 'gauge' | 'histogram' | 'summary';
}

export interface TraceSpan {
    traceId: string;
    spanId: string;
    parentSpanId?: string;
    name: string;
    startTime: number;
    endTime?: number;
    duration?: number;
    tags: Record<string, string>;
    logs: Array<{ timestamp: number; fields: Record<string, any> }>;
}

export interface PerformanceProfile {
    operation: string;
    duration: number;
    cpuTime: number;
    memoryDelta: number;
    callCount: number;
    errorCount: number;
    p50: number;
    p95: number;
    p99: number;
}

export class MetricsCollector {
    private metrics: Map<string, Metric[]> = new Map();
    private maxMetrics: number = 10000;

    /**
     * Record a metric
     */
    record(metric: Omit<Metric, 'timestamp'>): void {
        const fullMetric: Metric = {
            ...metric,
            timestamp: Date.now()
        };

        if (!this.metrics.has(metric.name)) {
            this.metrics.set(metric.name, []);
        }

        const metricList = this.metrics.get(metric.name)!;
        metricList.push(fullMetric);

        // Trim if exceeds max
        if (metricList.length > this.maxMetrics) {
            metricList.shift();
        }
    }

    /**
     * Increment counter
     */
    increment(name: string, value: number = 1, tags: Record<string, string> = {}): void {
        this.record({
            name,
            value,
            tags,
            type: 'counter'
        });
    }

    /**
     * Set gauge value
     */
    gauge(name: string, value: number, tags: Record<string, string> = {}): void {
        this.record({
            name,
            value,
            tags,
            type: 'gauge'
        });
    }

    /**
     * Record histogram value
     */
    histogram(name: string, value: number, tags: Record<string, string> = {}): void {
        this.record({
            name,
            value,
            tags,
            type: 'histogram'
        });
    }

    /**
     * Get metrics
     */
    getMetrics(name?: string, since?: number): Metric[] {
        if (name) {
            const metrics = this.metrics.get(name) || [];
            if (since) {
                return metrics.filter(m => m.timestamp >= since);
            }
            return metrics;
        }

        // Return all metrics
        const allMetrics: Metric[] = [];
        for (const metrics of this.metrics.values()) {
            allMetrics.push(...metrics);
        }

        if (since) {
            return allMetrics.filter(m => m.timestamp >= since);
        }

        return allMetrics;
    }

    /**
     * Get aggregated statistics
     */
    getStats(name: string, since?: number): {
        count: number;
        sum: number;
        avg: number;
        min: number;
        max: number;
        p50: number;
        p95: number;
        p99: number;
    } {
        const metrics = this.getMetrics(name, since);
        if (metrics.length === 0) {
            return { count: 0, sum: 0, avg: 0, min: 0, max: 0, p50: 0, p95: 0, p99: 0 };
        }

        const values = metrics.map(m => m.value).sort((a, b) => a - b);
        const sum = values.reduce((a, b) => a + b, 0);
        const avg = sum / values.length;
        const min = values[0];
        const max = values[values.length - 1];
        const p50 = values[Math.floor(values.length * 0.5)];
        const p95 = values[Math.floor(values.length * 0.95)];
        const p99 = values[Math.floor(values.length * 0.99)];

        return { count: values.length, sum, avg, min, max, p50, p95, p99 };
    }
}

export class Tracer {
    private spans: Map<string, TraceSpan> = new Map();
    private activeSpans: Map<string, string> = new Map(); // traceId -> currentSpanId

    /**
     * Start a trace span
     */
    startSpan(
        traceId: string,
        name: string,
        parentSpanId?: string,
        tags: Record<string, string> = {}
    ): string {
        const spanId = `span_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
        
        const span: TraceSpan = {
            traceId,
            spanId,
            parentSpanId,
            name,
            startTime: Date.now(),
            tags,
            logs: []
        };

        this.spans.set(spanId, span);
        this.activeSpans.set(traceId, spanId);

        return spanId;
    }

    /**
     * End a trace span
     */
    endSpan(spanId: string): void {
        const span = this.spans.get(spanId);
        if (span) {
            span.endTime = Date.now();
            span.duration = span.endTime - span.startTime;
            
            // Remove from active spans
            for (const [traceId, activeSpanId] of this.activeSpans.entries()) {
                if (activeSpanId === spanId) {
                    this.activeSpans.delete(traceId);
                    break;
                }
            }
        }
    }

    /**
     * Add log to span
     */
    log(spanId: string, fields: Record<string, any>): void {
        const span = this.spans.get(spanId);
        if (span) {
            span.logs.push({
                timestamp: Date.now(),
                fields
            });
        }
    }

    /**
     * Get trace
     */
    getTrace(traceId: string): TraceSpan[] {
        return Array.from(this.spans.values())
            .filter(s => s.traceId === traceId)
            .sort((a, b) => a.startTime - b.startTime);
    }

    /**
     * Get span
     */
    getSpan(spanId: string): TraceSpan | undefined {
        return this.spans.get(spanId);
    }
}

export class PerformanceProfiler {
    private profiles: Map<string, PerformanceProfile> = new Map();
    private measurements: Map<string, number[]> = new Map();

    /**
     * Start profiling an operation
     */
    start(operation: string): () => void {
        const startTime = Date.now();
        const startCpu = process.cpuUsage();
        const startMemory = process.memoryUsage().heapUsed;

        return () => {
            const endTime = Date.now();
            const endCpu = process.cpuUsage(startCpu);
            const endMemory = process.memoryUsage().heapUsed;

            const duration = endTime - startTime;
            const cpuTime = (endCpu.user + endCpu.system) / 1000; // Convert to ms
            const memoryDelta = endMemory - startMemory;

            this.recordMeasurement(operation, duration, cpuTime, memoryDelta);
        };
    }

    /**
     * Record measurement
     */
    private recordMeasurement(
        operation: string,
        duration: number,
        cpuTime: number,
        memoryDelta: number
    ): void {
        if (!this.measurements.has(operation)) {
            this.measurements.set(operation, []);
        }

        const durations = this.measurements.get(operation)!;
        durations.push(duration);

        // Update profile
        const durationsSorted = [...durations].sort((a, b) => a - b);
        const profile: PerformanceProfile = {
            operation,
            duration,
            cpuTime,
            memoryDelta,
            callCount: durations.length,
            errorCount: 0, // Would track errors separately
            p50: durationsSorted[Math.floor(durationsSorted.length * 0.5)],
            p95: durationsSorted[Math.floor(durationsSorted.length * 0.95)],
            p99: durationsSorted[Math.floor(durationsSorted.length * 0.99)]
        };

        this.profiles.set(operation, profile);
    }

    /**
     * Get profile for operation
     */
    getProfile(operation: string): PerformanceProfile | undefined {
        return this.profiles.get(operation);
    }

    /**
     * Get all profiles
     */
    getAllProfiles(): PerformanceProfile[] {
        return Array.from(this.profiles.values());
    }
}

/**
 * Unified observability system
 */
export class ObservabilitySystem {
    public metrics: MetricsCollector;
    public tracer: Tracer;
    public profiler: PerformanceProfiler;

    constructor() {
        this.metrics = new MetricsCollector();
        this.tracer = new Tracer();
        this.profiler = new PerformanceProfiler();
    }

    /**
     * Create trace and profile wrapper
     */
    async trace<T>(
        traceId: string,
        operation: string,
        fn: () => Promise<T>
    ): Promise<T> {
        const spanId = this.tracer.startSpan(traceId, operation);
        const stopProfiling = this.profiler.start(operation);

        try {
            const result = await fn();
            this.metrics.increment(`${operation}.success`);
            return result;
        } catch (error) {
            this.metrics.increment(`${operation}.error`);
            this.tracer.log(spanId, { error: String(error) });
            throw error;
        } finally {
            stopProfiling();
            this.tracer.endSpan(spanId);
            this.metrics.histogram(`${operation}.duration`, Date.now() - this.tracer.getSpan(spanId)!.startTime);
        }
    }
}




















