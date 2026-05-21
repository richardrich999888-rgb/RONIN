/**
 * KAIRON - Observability System Tests
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { ObservabilitySystem, MetricsCollector, Tracer, PerformanceProfiler } from '../../src/monitoring/Observability';

describe('ObservabilitySystem', () => {
    let observability: ObservabilitySystem;

    beforeEach(() => {
        observability = new ObservabilitySystem();
    });

    describe('MetricsCollector', () => {
        it('should record and retrieve metrics', () => {
            const collector = new MetricsCollector();
            collector.record({
                name: 'test.metric',
                value: 42,
                tags: { host: 'localhost' },
                type: 'gauge'
            });

            const metrics = collector.getMetrics('test.metric');
            expect(metrics).toHaveLength(1);
            expect(metrics[0].value).toBe(42);
            expect(metrics[0].tags.host).toBe('localhost');
        });

        it('should increment counters', () => {
            const collector = new MetricsCollector();
            collector.increment('test.counter', 1);
            collector.increment('test.counter', 5);

            const metrics = collector.getMetrics('test.counter');
            expect(metrics).toHaveLength(2);
            expect(metrics[0].value).toBe(1);
            expect(metrics[1].value).toBe(5);
        });

        it('should calculate statistics', () => {
            const collector = new MetricsCollector();
            for (let i = 1; i <= 100; i++) {
                collector.record({
                    name: 'test.stats',
                    value: i,
                    tags: {},
                    type: 'histogram'
                });
            }

            const stats = collector.getStats('test.stats');
            expect(stats.count).toBe(100);
            expect(stats.min).toBe(1);
            expect(stats.max).toBe(100);
            expect(stats.avg).toBe(50.5);
            expect(stats.p50).toBe(51);
            expect(stats.p95).toBe(96);
        });
    });

    describe('Tracer', () => {
        it('should create and end spans', () => {
            const tracer = new Tracer();
            const traceId = 'trace-1';
            const spanId = tracer.startSpan(traceId, 'op-1');

            expect(spanId).toBeDefined();
            const span = tracer.getSpan(spanId);
            expect(span?.name).toBe('op-1');
            expect(span?.endTime).toBeUndefined();

            tracer.endSpan(spanId);
            expect(span?.endTime).toBeDefined();
            expect(span?.duration).toBeGreaterThanOrEqual(0);
        });

        it('should track trace hierarchy', () => {
            const tracer = new Tracer();
            const traceId = 'trace-1';
            const parentId = tracer.startSpan(traceId, 'parent');
            const childId = tracer.startSpan(traceId, 'child', parentId);

            const trace = tracer.getTrace(traceId);
            expect(trace).toHaveLength(2);
            expect(trace[0].spanId).toBe(parentId);
            expect(trace[1].parentSpanId).toBe(parentId);
        });

        it('should log to spans', () => {
            const tracer = new Tracer();
            const spanId = tracer.startSpan('t1', 'op');
            tracer.log(spanId, { event: 'checkpoint', status: 'ok' });

            const span = tracer.getSpan(spanId);
            expect(span?.logs).toHaveLength(1);
            expect(span?.logs[0].fields.event).toBe('checkpoint');
        });
    });

    describe('PerformanceProfiler', () => {
        it('should profile operations', async () => {
            const profiler = new PerformanceProfiler();
            const end = profiler.start('heavy-op');

            // Simulate work
            await new Promise(resolve => setTimeout(resolve, 10));

            end();

            const profile = profiler.getProfile('heavy-op');
            expect(profile).toBeDefined();
            expect(profile?.callCount).toBe(1);
            expect(profile?.duration).toBeGreaterThanOrEqual(10);
        });
    });

    describe('ObservabilitySystem Integration', () => {
        it('should trace async functions', async () => {
            const result = await observability.trace('trace-123', 'test-op', async () => {
                return 'done';
            });

            expect(result).toBe('done');
            expect(observability.metrics.getMetrics('test-op.success')).toHaveLength(1);
            expect(observability.metrics.getMetrics('test-op.duration')).toHaveLength(1);
            expect(observability.tracer.getTrace('trace-123')).toHaveLength(1);
        });

        it('should handle errors in traces', async () => {
            await expect(observability.trace('trace-err', 'fail-op', async () => {
                throw new Error('failed');
            })).rejects.toThrow('failed');

            expect(observability.metrics.getMetrics('fail-op.error')).toHaveLength(1);
            const trace = observability.tracer.getTrace('trace-err');
            expect(trace[0].logs[0].fields.error).toBe('Error: failed');
        });
    });
});
