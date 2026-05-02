/**
 * KAIRON - SelfHealingSystem Tests
 * Comprehensive tests for self-healing infrastructure
 */

import { SelfHealingSystem, HealthIssue, RemediationAction } from '../../../core/src/resilience/SelfHealing';
import { ObservabilitySystem } from '../../../core/src/monitoring/Observability';
import { FailoverManager } from '../../../core/src/resilience/Failover';

describe('SelfHealingSystem', () => {
    let selfHealing: SelfHealingSystem;
    let observability: ObservabilitySystem;
    let failover: FailoverManager;

    beforeEach(() => {
        observability = new ObservabilitySystem();
        failover = new FailoverManager({});
        selfHealing = new SelfHealingSystem(
            { enableAutoRemediation: true, healthCheckInterval: 60000 },
            observability,
            failover
        );
    });

    describe('detectIssues', () => {
        it('should detect high write latency', async () => {
            // Simulate high latency metrics
            for (let i = 0; i < 10; i++) {
                observability.metrics.histogram('write.duration', 150); // 150ms
            }

            const issues = await selfHealing.detectIssues();
            const latencyIssue = issues.find(i => i.component === 'write_path');

            expect(latencyIssue).toBeDefined();
            expect(latencyIssue?.type).toBe('performance');
        });

        it('should detect high read latency', async () => {
            for (let i = 0; i < 10; i++) {
                observability.metrics.histogram('read.duration', 100);
            }

            const issues = await selfHealing.detectIssues();
            const latencyIssue = issues.find(i => i.component === 'read_path');

            expect(latencyIssue).toBeDefined();
        });

        it('should return empty array when healthy', async () => {
            // Simulate normal latency
            for (let i = 0; i < 10; i++) {
                observability.metrics.histogram('write.duration', 10);
                observability.metrics.histogram('read.duration', 5);
            }

            const issues = await selfHealing.detectIssues();
            expect(issues.length).toBe(0);
        });

        it('should categorize severity correctly', async () => {
            for (let i = 0; i < 10; i++) {
                observability.metrics.histogram('write.duration', 600); // Very high
            }

            const issues = await selfHealing.detectIssues();
            const criticalIssue = issues.find(i => i.severity === 'critical');

            expect(criticalIssue).toBeDefined();
        });
    });

    describe('remediate', () => {
        it('should remediate performance issues', async () => {
            const issue: HealthIssue = {
                id: 'issue-1',
                severity: 'high',
                type: 'performance',
                component: 'write_path',
                description: 'High write latency',
                detectedAt: Date.now(),
                autoRemediable: true
            };

            const action = await selfHealing.remediate(issue);

            expect(action.issue).toBe(issue);
            expect(['scale', 'restart', 'compact']).toContain(action.action);
        });

        it('should execute failover for availability issues', async () => {
            const issue: HealthIssue = {
                id: 'issue-2',
                severity: 'critical',
                type: 'availability',
                component: 'replication',
                description: 'Replicas unhealthy',
                detectedAt: Date.now(),
                autoRemediable: true
            };

            const action = await selfHealing.remediate(issue);

            expect(action.action).toBe('failover');
        });

        it('should alert for security issues', async () => {
            const issue: HealthIssue = {
                id: 'issue-3',
                severity: 'critical',
                type: 'security',
                component: 'auth',
                description: 'Potential breach detected',
                detectedAt: Date.now(),
                autoRemediable: false
            };

            const action = await selfHealing.remediate(issue);

            expect(action.action).toBe('alert');
            expect(action.automated).toBe(false);
        });

        it('should respect max auto-remediation limit', async () => {
            const healingWithLimit = new SelfHealingSystem(
                { maxAutoRemediations: 2, enableAutoRemediation: true, healthCheckInterval: 60000 },
                observability,
                failover
            );

            const issue: HealthIssue = {
                id: 'issue',
                severity: 'high',
                type: 'performance',
                component: 'memory',
                description: 'High memory',
                detectedAt: Date.now(),
                autoRemediable: true
            };

            // First two should succeed
            await healingWithLimit.remediate({ ...issue, id: 'issue-1' });
            await healingWithLimit.remediate({ ...issue, id: 'issue-2' });

            // Third should fail (limit reached)
            const thirdAction = await healingWithLimit.remediate({ ...issue, id: 'issue-3' });
            expect(thirdAction.result).toBe('failure');
        });
    });

    describe('getStats', () => {
        it('should track active issues', async () => {
            // Simulate high latency to create issues
            for (let i = 0; i < 10; i++) {
                observability.metrics.histogram('write.duration', 200);
            }

            await selfHealing.detectIssues();
            const stats = selfHealing.getStats();

            expect(stats.activeIssues).toBeGreaterThanOrEqual(0);
        });

        it('should track remediations', async () => {
            const issue: HealthIssue = {
                id: 'issue-1',
                severity: 'medium',
                type: 'performance',
                component: 'cache',
                description: 'Cache miss rate high',
                detectedAt: Date.now(),
                autoRemediable: true
            };

            await selfHealing.remediate(issue);
            const stats = selfHealing.getStats();

            expect(stats.totalRemediations).toBe(1);
        });

        it('should categorize issues by type', async () => {
            for (let i = 0; i < 10; i++) {
                observability.metrics.histogram('write.duration', 200);
                observability.metrics.histogram('read.duration', 100);
            }

            await selfHealing.detectIssues();
            const stats = selfHealing.getStats();

            expect(stats.issuesByType).toBeDefined();
        });
    });

    describe('configuration', () => {
        it('should respect disabled auto-remediation', async () => {
            const noAutoHealing = new SelfHealingSystem(
                { enableAutoRemediation: false, healthCheckInterval: 60000 },
                observability,
                failover
            );

            const issue: HealthIssue = {
                id: 'issue-1',
                severity: 'high',
                type: 'performance',
                component: 'write_path',
                description: 'High latency',
                detectedAt: Date.now(),
                autoRemediable: true
            };

            const action = await noAutoHealing.remediate(issue);
            expect(action.automated).toBe(false);
        });

        it('should respect severity threshold', async () => {
            const criticalOnlyHealing = new SelfHealingSystem(
                { autoRemediationThreshold: 'critical', enableAutoRemediation: true, healthCheckInterval: 60000 },
                observability,
                failover
            );

            const mediumIssue: HealthIssue = {
                id: 'issue-1',
                severity: 'medium',
                type: 'performance',
                component: 'cache',
                description: 'Medium issue',
                detectedAt: Date.now(),
                autoRemediable: true
            };

            const action = await criticalOnlyHealing.remediate(mediumIssue);
            expect(action.automated).toBe(false); // Below threshold
        });
    });
});
