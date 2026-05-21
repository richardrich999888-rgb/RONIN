/**
 * KAIRON - Practical Platform Tests
 * Tests for practical platform implementation
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { PracticalPlatform } from '../src/platform/PracticalPlatform';
import { AuditLogger } from '../src/security/AuditLogger';

describe('PracticalPlatform', () => {
    let platform: PracticalPlatform;

    beforeEach(() => {
        platform = new PracticalPlatform({
            enableAutoSync: false, // Disable for tests
            enableDataCollection: true,
            enableNetworkEffects: true
        });
    });

    afterEach(() => {
        platform.destroy();
    });

    describe('Node Management', () => {
        it('should create nodes', async () => {
            const node1 = await platform.createNode('node-1');
            expect(node1).toBeDefined();
            expect(node1.getNodeId()).toBe('node-1');
        });

        it('should connect nodes', async () => {
            await platform.createNode('node-1');
            await platform.createNode('node-2');

            await platform.connectNodes('node-1', 'node-2');

            const networkMetrics = platform.getNetworkEffects();
            expect(networkMetrics.totalNodes).toBe(2);
            expect(networkMetrics.totalConnections).toBeGreaterThan(0);
        });
    });

    describe('Data Operations', () => {
        it('should set and get values', async () => {
            await platform.createNode('node-1');

            await platform.set('node-1', 'key1', 'value1');
            const value = platform.get('node-1', 'key1');

            expect(value).toBeDefined();
        });
    });

    describe('Platform Ecosystem', () => {
        it('should register developers', () => {
            const devId = platform.registerDeveloper('Dev', 'dev@example.com');
            expect(devId).toBeDefined();
        });

        it('should publish extensions', () => {
            const devId = platform.registerDeveloper('Dev', 'dev@example.com');
            const extId = platform.publishExtension(devId, 'Extension', 'analytics', 'code', 100);

            expect(extId).toBeDefined();
        });

        it('should install extensions', async () => {
            await platform.createNode('node-1');
            const devId = platform.registerDeveloper('Dev', 'dev@example.com');
            const extId = platform.publishExtension(devId, 'Extension', 'analytics', 'code', 100);

            await platform.installExtension('node-1', extId);

            const metrics = platform.getMetrics();
            expect(metrics.totalDownloads).toBeGreaterThan(0);
        });
    });

    describe('Enterprise Integrations', () => {
        it('should create integrations', async () => {
            await platform.createNode('node-1');

            const integrationId = await platform.createIntegration(
                'node-1',
                'erp',
                'SAP',
                {
                    type: 'erp',
                    endpoint: 'https://sap.example.com/api',
                    apiKey: 'xxx',
                    syncDirection: 'bidirectional',
                    syncInterval: 60000
                }
            );

            expect(integrationId).toBeDefined();
        });

        it('should sync integration data', async () => {
            await platform.createNode('node-1');

            const integrationId = await platform.createIntegration(
                'node-1',
                'erp',
                'SAP',
                {
                    type: 'erp',
                    endpoint: 'https://sap.example.com/api',
                    apiKey: 'xxx',
                    syncDirection: 'bidirectional'
                }
            );

            await platform.syncIntegration('node-1', integrationId, 1000);

            const lockIn = platform.getEnterpriseLockIn();
            expect(lockIn.totalRecordsSynced).toBeGreaterThan(0);
        });
    });

    describe('Valuation', () => {
        it('should calculate valuation', async () => {
            await platform.createNode('node-1');
            await platform.createNode('node-2');
            await platform.connectNodes('node-1', 'node-2');

            const valuation = platform.getValuation();
            expect(valuation.currentValuation).toBeGreaterThan(0);
            expect(valuation.billionDollarProbability).toBeGreaterThanOrEqual(0);
            expect(valuation.billionDollarProbability).toBeLessThanOrEqual(100);
        });

        it('should project future valuations', async () => {
            await platform.createNode('node-1');

            const valuation = platform.getValuation();
            expect(valuation.projectedValuation1Year).toBeGreaterThan(valuation.currentValuation);
            expect(valuation.projectedValuation3Year).toBeGreaterThan(valuation.projectedValuation1Year);
            expect(valuation.projectedValuation5Year).toBeGreaterThan(valuation.projectedValuation3Year);
        });
    });

    describe('Network Effects', () => {
        it('should track network effects', async () => {
            await platform.createNode('node-1');
            await platform.createNode('node-2');
            await platform.connectNodes('node-1', 'node-2');

            const network = platform.getNetworkEffects();
            expect(network.totalNodes).toBe(2);
            expect(network.networkEffectMultiplier).toBeGreaterThanOrEqual(1.0);
        });
    });

    describe('Data Moat', () => {
        it('should collect data points', async () => {
            await platform.createNode('node-1');

            await platform.set('node-1', 'metric-1', 100);
            await platform.set('node-1', 'metric-2', 200);

            const dataMoat = platform.getDataMoat();
            expect(dataMoat.totalDataPoints).toBeGreaterThan(0);
        });

        it('should generate insights', async () => {
            await platform.createNode('node-1');

            // Collect multiple data points
            for (let i = 0; i < 10; i++) {
                await platform.set('node-1', `metric-${i}`, Math.random() * 1000);
            }

            const insights = platform.getInsights();
            // May or may not have insights depending on patterns
            expect(Array.isArray(insights)).toBe(true);
        });
    });

    describe('Enterprise Lock-In', () => {
        it('should calculate switching costs', async () => {
            await platform.createNode('node-1');

            await platform.createIntegration('node-1', 'erp', 'SAP', {
                type: 'erp',
                endpoint: 'https://sap.example.com/api',
                apiKey: 'xxx',
                syncDirection: 'bidirectional'
            });

            await platform.syncIntegration('node-1',
                platform.getEnterpriseIntegrations()[0].id,
                10000
            );

            const lockIn = platform.getEnterpriseLockIn();
            expect(lockIn.switchingCost).toBeGreaterThan(0);
            expect(lockIn.lockInScore).toBeGreaterThan(0);
        });
    });
});




















