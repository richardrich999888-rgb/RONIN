/**
 * KAIRON - PredictiveAnalyticsEngine Tests
 * Comprehensive tests for time-series forecasting and capacity planning
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { PredictiveAnalyticsEngine, Forecast, UsagePattern } from '../../../core/src/analytics/PredictiveAnalytics';
import { ObservabilitySystem } from '../../../core/src/monitoring/Observability';

describe('PredictiveAnalyticsEngine', () => {
    let analytics: PredictiveAnalyticsEngine;
    let observability: ObservabilitySystem;

    beforeEach(() => {
        observability = new ObservabilitySystem();
        analytics = new PredictiveAnalyticsEngine(observability);
    });

    describe('forecast', () => {
        beforeEach(() => {
            // Seed with historical data
            const engine = analytics as any;
            const history = [];
            for (let i = 0; i < 100; i++) {
                history.push({
                    timestamp: Date.now() - (100 - i) * 3600000,
                    value: 50 + i * 0.5 + Math.random() * 10 // Upward trend
                });
            }
            engine.timeSeriesData.set('test.metric', history);
        });

        it('should generate forecasts for future hours', async () => {
            const forecasts = await analytics.forecast('test.metric', 24);

            expect(forecasts.length).toBe(24);
            forecasts.forEach(f => {
                expect(f.predicted).toBeGreaterThan(0);
                expect(f.confidence).toBeGreaterThan(0);
                expect(f.confidence).toBeLessThanOrEqual(1);
            });
        });

        it('should include confidence intervals', async () => {
            const forecasts = await analytics.forecast('test.metric', 12);

            forecasts.forEach(f => {
                expect(f.lower).toBeLessThanOrEqual(f.predicted);
                expect(f.upper).toBeGreaterThanOrEqual(f.predicted);
            });
        });

        it('should decrease confidence over time', async () => {
            const forecasts = await analytics.forecast('test.metric', 24);

            // Earlier forecasts should have higher confidence
            expect(forecasts[0].confidence).toBeGreaterThan(forecasts[23].confidence);
        });

        it('should throw error with insufficient data', async () => {
            await expect(analytics.forecast('nonexistent.metric', 24))
                .rejects.toThrow('Insufficient data');
        });

        it('should detect upward trends', async () => {
            const forecasts = await analytics.forecast('test.metric', 24);

            // With upward trend, later predictions should be higher
            expect(forecasts[23].predicted).toBeGreaterThan(forecasts[0].predicted);
        });
    });

    describe('detectPatterns', () => {
        beforeEach(() => {
            const engine = analytics as any;
            const history = [];

            // Simulate weekly pattern (higher on weekdays)
            for (let day = 0; day < 14; day++) {
                for (let hour = 0; hour < 24; hour++) {
                    const isWeekday = (day % 7) < 5;
                    const isBusinessHours = hour >= 9 && hour <= 17;

                    history.push({
                        timestamp: Date.now() - (14 - day) * 86400000 - (24 - hour) * 3600000,
                        value: (isWeekday && isBusinessHours) ? 100 : 30
                    });
                }
            }
            engine.timeSeriesData.set('usage.metric', history);
        });

        it('should detect hourly patterns', async () => {
            const patterns = await analytics.detectPatterns('usage.metric');

            expect(patterns.length).toBeGreaterThan(0);
            patterns.forEach(p => {
                expect(p.hourOfDay).toBeGreaterThanOrEqual(0);
                expect(p.hourOfDay).toBeLessThan(24);
            });
        });

        it('should detect daily patterns', async () => {
            const patterns = await analytics.detectPatterns('usage.metric');

            patterns.forEach(p => {
                expect(p.dayOfWeek).toBeGreaterThanOrEqual(0);
                expect(p.dayOfWeek).toBeLessThan(7);
            });
        });

        it('should calculate average and peak load', async () => {
            const patterns = await analytics.detectPatterns('usage.metric');

            patterns.forEach(p => {
                expect(p.avgLoad).toBeGreaterThan(0);
                expect(p.peakLoad).toBeGreaterThanOrEqual(p.avgLoad);
            });
        });
    });

    describe('predictCapacity', () => {
        beforeEach(() => {
            const engine = analytics as any;

            // Simulate growing CPU usage
            const cpuHistory = [];
            for (let i = 0; i < 168; i++) { // 7 days
                cpuHistory.push({
                    timestamp: Date.now() - (168 - i) * 3600000,
                    value: 40 + i * 0.3 // Growing toward threshold
                });
            }
            engine.timeSeriesData.set('cpu.usage', cpuHistory);

            // Simulate stable memory
            const memHistory = [];
            for (let i = 0; i < 168; i++) {
                memHistory.push({
                    timestamp: Date.now() - (168 - i) * 3600000,
                    value: 50 + Math.random() * 5
                });
            }
            engine.timeSeriesData.set('memory.usage', memHistory);

            // Simulate storage usage
            const storageHistory = [];
            for (let i = 0; i < 168; i++) {
                storageHistory.push({
                    timestamp: Date.now() - (168 - i) * 3600000,
                    value: 60 + i * 0.1
                });
            }
            engine.timeSeriesData.set('storage.usage', storageHistory);
        });

        it('should predict capacity for multiple metrics', async () => {
            const forecasts = await analytics.predictCapacity();

            expect(forecasts.length).toBeGreaterThan(0);
            expect(forecasts.some(f => f.metric === 'cpu')).toBe(true);
        });

        it('should provide recommendations', async () => {
            const forecasts = await analytics.predictCapacity();

            forecasts.forEach(f => {
                expect(f.recommendation).toBeTruthy();
                expect(typeof f.recommendation).toBe('string');
            });
        });

        it('should estimate days until capacity', async () => {
            const forecasts = await analytics.predictCapacity();
            const cpuForecast = forecasts.find(f => f.metric === 'cpu');

            if (cpuForecast) {
                expect(typeof cpuForecast.daysUntilCapacity).toBe('number');
            }
        });
    });

    describe('predictAnomalies', () => {
        beforeEach(() => {
            const engine = analytics as any;

            // Create predictable pattern
            const history = [];
            for (let day = 0; day < 7; day++) {
                for (let hour = 0; hour < 24; hour++) {
                    history.push({
                        timestamp: Date.now() - (7 - day) * 86400000 - (24 - hour) * 3600000,
                        value: 50 // Stable baseline
                    });
                }
            }
            engine.timeSeriesData.set('stable.metric', history);
        });

        it('should predict future anomalies', async () => {
            const anomalies = await analytics.predictAnomalies('stable.metric');

            expect(Array.isArray(anomalies)).toBe(true);
            anomalies.forEach(a => {
                expect(a.anomalyProbability).toBeGreaterThanOrEqual(0);
                expect(a.anomalyProbability).toBeLessThanOrEqual(1);
                expect(a.reason).toBeTruthy();
            });
        });
    });

    describe('recommendScaling', () => {
        beforeEach(() => {
            const engine = analytics as any;

            // High CPU usage approaching capacity
            const cpuHistory = [];
            for (let i = 0; i < 168; i++) {
                cpuHistory.push({
                    timestamp: Date.now() - (168 - i) * 3600000,
                    value: 70 + i * 0.2 // Approaching threshold (90)
                });
            }
            engine.timeSeriesData.set('cpu.usage', cpuHistory);

            const memHistory = [];
            for (let i = 0; i < 168; i++) {
                memHistory.push({
                    timestamp: Date.now() - (168 - i) * 3600000,
                    value: 50
                });
            }
            engine.timeSeriesData.set('memory.usage', memHistory);

            const storageHistory = [];
            for (let i = 0; i < 168; i++) {
                storageHistory.push({
                    timestamp: Date.now() - (168 - i) * 3600000,
                    value: 40
                });
            }
            engine.timeSeriesData.set('storage.usage', storageHistory);
        });

        it('should recommend scale up when nearing capacity', async () => {
            const recommendations = await analytics.recommendScaling();

            expect(recommendations.length).toBeGreaterThan(0);
            const scaleUp = recommendations.find(r => r.action === 'scale_up');
            expect(scaleUp).toBeDefined();
        });

        it('should include urgency levels', async () => {
            const recommendations = await analytics.recommendScaling();

            recommendations.forEach(r => {
                expect(['low', 'medium', 'high']).toContain(r.urgency);
            });
        });

        it('should provide reasons for recommendations', async () => {
            const recommendations = await analytics.recommendScaling();

            recommendations.forEach(r => {
                expect(r.reason).toBeTruthy();
                expect(typeof r.reason).toBe('string');
            });
        });
    });

    describe('getStats', () => {
        it('should track metrics being monitored', async () => {
            const engine = analytics as any;
            engine.timeSeriesData.set('metric1', [{ timestamp: Date.now(), value: 1 }]);
            engine.timeSeriesData.set('metric2', [{ timestamp: Date.now(), value: 2 }]);

            const stats = analytics.getStats();

            expect(stats.metricsTracked).toBe(2);
        });

        it('should count total data points', async () => {
            const engine = analytics as any;
            engine.timeSeriesData.set('metric1', [
                { timestamp: Date.now(), value: 1 },
                { timestamp: Date.now(), value: 2 },
                { timestamp: Date.now(), value: 3 }
            ]);

            const stats = analytics.getStats();

            expect(stats.dataPoints).toBe(3);
        });
    });
});
