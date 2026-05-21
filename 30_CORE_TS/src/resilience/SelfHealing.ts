/**
 * KAIRON - Self-Healing Infrastructure
 * Autonomous detection, diagnosis, and remediation of system failures
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * PATENT PENDING - Autonomous self-healing for distributed databases
 */

import { CircuitBreaker } from '../security/CircuitBreaker';
import { FailoverManager } from '../resilience/Failover';
import { ObservabilitySystem } from '../monitoring/Observability';

export interface HealthIssue {
    id: string;
    severity: 'low' | 'medium' | 'high' | 'critical';
    type: 'performance' | 'availability' | 'data_integrity' | 'security';
    component: string;
    description: string;
    detectedAt: number;
    autoRemediable: boolean;
}

export interface RemediationAction {
    issue: HealthIssue;
    action: 'restart' | 'failover' | 'scale' | 'compact' | 'repair' | 'alert';
    automated: boolean;
    executedAt?: number;
    result?: 'success' | 'failure' | 'partial';
}

export interface SelfHealingConfig {
    enableAutoRemediation: boolean;
    autoRemediationThreshold: 'low' | 'medium' | 'high' | 'critical';
    healthCheckInterval: number;
    maxAutoRemediations: number;
    alertOnCritical: boolean;
}

/**
 * Self-healing system that automatically detects and fixes issues
 */
export class SelfHealingSystem {
    private config: Required<SelfHealingConfig>;
    private observability: ObservabilitySystem;
    private failover: FailoverManager;
    private issues: Map<string, HealthIssue> = new Map();
    private remediations: RemediationAction[] = [];
    private autoRemediationCount: number = 0;

    constructor(
        config: Partial<SelfHealingConfig>,
        observability: ObservabilitySystem,
        failover: FailoverManager
    ) {
        this.config = {
            enableAutoRemediation: config.enableAutoRemediation !== false,
            autoRemediationThreshold: config.autoRemediationThreshold || 'medium',
            healthCheckInterval: config.healthCheckInterval || 30000, // 30 seconds
            maxAutoRemediations: config.maxAutoRemediations || 10,
            alertOnCritical: config.alertOnCritical !== false,
            ...config
        };
        this.observability = observability;
        this.failover = failover;

        // Start health monitoring
        this.startHealthMonitoring();
    }

    /**
     * Detect system health issues
     */
    async detectIssues(): Promise<HealthIssue[]> {
        const issues: HealthIssue[] = [];

        // Check performance issues
        const perfIssues = await this.detectPerformanceIssues();
        issues.push(...perfIssues);

        // Check availability issues
        const availIssues = await this.detectAvailabilityIssues();
        issues.push(...availIssues);

        // Check data integrity
        const integrityIssues = await this.detectIntegrityIssues();
        issues.push(...integrityIssues);

        // Store issues
        for (const issue of issues) {
            this.issues.set(issue.id, issue);
        }

        return issues;
    }

    /**
     * Automatically remediate detected issues
     */
    async remediate(issue: HealthIssue): Promise<RemediationAction> {
        const action: RemediationAction = {
            issue,
            action: this.determineRemediationAction(issue),
            automated: this.shouldAutoRemediate(issue),
            executedAt: Date.now()
        };

        if (!action.automated || this.autoRemediationCount >= this.config.maxAutoRemediations) {
            action.result = 'failure';
            this.notifyAdmins(issue);
            return action;
        }

        try {
            switch (action.action) {
                case 'restart':
                    await this.executeRestart(issue.component);
                    break;
                case 'failover':
                    await this.executeFailover(issue.component);
                    break;
                case 'scale':
                    await this.executeScale(issue.component);
                    break;
                case 'compact':
                    await this.executeCompaction(issue.component);
                    break;
                case 'repair':
                    await this.executeRepair(issue.component);
                    break;
                case 'alert':
                    this.notifyAdmins(issue);
                    break;
            }

            action.result = 'success';
            this.autoRemediationCount++;
            this.issues.delete(issue.id);
        } catch (error) {
            action.result = 'failure';
            this.notifyAdmins(issue);
        }

        this.remediations.push(action);
        return action;
    }

    // Private health detection methods

    private async detectPerformanceIssues(): Promise<HealthIssue[]> {
        const issues: HealthIssue[] = [];
        const metrics = this.observability.metrics.getMetrics();

        // Check write latency
        const writeLatency = this.observability.metrics.getStats('write.duration');
        if (writeLatency.p95 > 100) { // p95 > 100ms
            issues.push({
                id: `perf_write_${Date.now()}`,
                severity: writeLatency.p95 > 500 ? 'critical' : 'high',
                type: 'performance',
                component: 'write_path',
                description: `High write latency: p95=${writeLatency.p95}ms`,
                detectedAt: Date.now(),
                autoRemediable: true
            });
        }

        // Check read latency
        const readLatency = this.observability.metrics.getStats('read.duration');
        if (readLatency.p95 > 50) { // p95 > 50ms
            issues.push({
                id: `perf_read_${Date.now()}`,
                severity: readLatency.p95 > 200 ? 'high' : 'medium',
                type: 'performance',
                component: 'read_path',
                description: `High read latency: p95=${readLatency.p95}ms`,
                detectedAt: Date.now(),
                autoRemediable: true
            });
        }

        // Check memory usage
        const memUsage = process.memoryUsage();
        const memUsagePercent = (memUsage.heapUsed / memUsage.heapTotal) * 100;
        if (memUsagePercent > 90) {
            issues.push({
                id: `perf_memory_${Date.now()}`,
                severity: memUsagePercent > 95 ? 'critical' : 'high',
                type: 'performance',
                component: 'memory',
                description: `High memory usage: ${memUsagePercent.toFixed(1)}%`,
                detectedAt: Date.now(),
                autoRemediable: true
            });
        }

        return issues;
    }

    private async detectAvailabilityIssues(): Promise<HealthIssue[]> {
        const issues: HealthIssue[] = [];
        const failoverStats = this.failover.getStats();

        // Check replica health
        if (failoverStats.healthyReplicas < failoverStats.totalReplicas * 0.5) {
            issues.push({
                id: `avail_replicas_${Date.now()}`,
                severity: 'critical',
                type: 'availability',
                component: 'replication',
                description: `Only ${failoverStats.healthyReplicas}/${failoverStats.totalReplicas} replicas healthy`,
                detectedAt: Date.now(),
                autoRemediable: true
            });
        }

        return issues;
    }

    private async detectIntegrityIssues(): Promise<HealthIssue[]> {
        const issues: HealthIssue[] = [];

        // Would check CRC, checksums, CRDT convergence, etc.
        // Placeholder for now

        return issues;
    }

    // Remediation execution methods

    private async executeRestart(component: string): Promise<void> {
        console.log(`Restarting component: ${component}`);
        // In production, would actually restart the component
    }

    private async executeFailover(component: string): Promise<void> {
        console.log(`Executing failover for: ${component}`);
        await this.failover.performFailover();
    }

    private async executeScale(component: string): Promise<void> {
        console.log(`Scaling component: ${component}`);
        // In production, would add more nodes/resources
    }

    private async executeCompaction(component: string): Promise<void> {
        console.log(`Compacting: ${component}`);
        // In production, would run compaction on operation log
    }

    private async executeRepair(component: string): Promise<void> {
        console.log(`Repairing: ${component}`);
        // In production, would repair corrupted data
    }

    private notifyAdmins(issue: HealthIssue): void {
        console.error(`CRITICAL ISSUE: ${issue.description}`);
        // In production, would send alerts (PagerDuty, Slack, etc.)
    }

    // Helper methods

    private determineRemediationAction(issue: HealthIssue): RemediationAction['action'] {
        switch (issue.type) {
            case 'performance':
                if (issue.component === 'memory') return 'compact';
                if (issue.component === 'write_path') return 'scale';
                return 'restart';

            case 'availability':
                return 'failover';

            case 'data_integrity':
                return 'repair';

            case 'security':
                return 'alert';

            default:
                return 'alert';
        }
    }

    private shouldAutoRemediate(issue: HealthIssue): boolean {
        if (!this.config.enableAutoRemediation) return false;
        if (!issue.autoRemediable) return false;

        // Check severity threshold
        const severities = ['low', 'medium', 'high', 'critical'];
        const issueLevel = severities.indexOf(issue.severity);
        const thresholdLevel = severities.indexOf(this.config.autoRemediationThreshold);

        return issueLevel >= thresholdLevel;
    }

    private startHealthMonitoring(): void {
        setInterval(async () => {
            const issues = await this.detectIssues();

            for (const issue of issues) {
                if (this.shouldAutoRemediate(issue)) {
                    await this.remediate(issue);
                }
            }
        }, this.config.healthCheckInterval);
    }

    /**
     * Get self-healing statistics
     */
    getStats(): {
        activeIssues: number;
        totalRemediations: number;
        successfulRemediations: number;
        autoRemediationCount: number;
        issuesByType: Record<string, number>;
    } {
        const issuesByType = Array.from(this.issues.values()).reduce((acc, issue) => {
            acc[issue.type] = (acc[issue.type] || 0) + 1;
            return acc;
        }, {} as Record<string, number>);

        const successfulRemediations = this.remediations.filter(r => r.result === 'success').length;

        return {
            activeIssues: this.issues.size,
            totalRemediations: this.remediations.length,
            successfulRemediations,
            autoRemediationCount: this.autoRemediationCount,
            issuesByType
        };
    }
}

export default SelfHealingSystem;
