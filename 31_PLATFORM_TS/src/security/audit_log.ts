/**
 * KAIRON Platform - Audit Logging
 * Comprehensive audit trail for compliance
 */

export interface AuditEvent {
    id: string;
    timestamp: number;
    userId: string;
    tenantId: string;
    action: string;
    resource: string;
    resourceId?: string;
    result: 'success' | 'failure';
    ipAddress: string;
    userAgent: string;
    metadata?: Record<string, any>;
}

export interface AuditFilter {
    userId?: string;
    tenantId?: string;
    action?: string;
    resource?: string;
    startTime?: number;
    endTime?: number;
    result?: 'success' | 'failure';
}

export class AuditLogger {
    private events: AuditEvent[] = [];
    private maxEvents: number = 1_000_000; // Keep last 1M events

    /**
     * Log audit event
     */
    async logEvent(event: Omit<AuditEvent, 'id' | 'timestamp'>): Promise<void> {
        const auditEvent: AuditEvent = {
            ...event,
            id: `audit_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            timestamp: Date.now(),
        };

        this.events.push(auditEvent);

        // Rotate if too many events
        if (this.events.length > this.maxEvents) {
            this.events = this.events.slice(-this.maxEvents);
        }
    }

    /**
     * Query audit events
     */
    async queryEvents(filter: AuditFilter): Promise<AuditEvent[]> {
        let results = this.events;

        if (filter.userId) {
            results = results.filter(e => e.userId === filter.userId);
        }
        if (filter.tenantId) {
            results = results.filter(e => e.tenantId === filter.tenantId);
        }
        if (filter.action) {
            results = results.filter(e => e.action === filter.action);
        }
        if (filter.resource) {
            results = results.filter(e => e.resource === filter.resource);
        }
        if (filter.startTime) {
            results = results.filter(e => e.timestamp >= filter.startTime!);
        }
        if (filter.endTime) {
            results = results.filter(e => e.timestamp <= filter.endTime!);
        }
        if (filter.result) {
            results = results.filter(e => e.result === filter.result);
        }

        return results.sort((a, b) => b.timestamp - a.timestamp);
    }

    /**
     * Export events
     */
    async exportEvents(format: 'json' | 'csv'): Promise<string> {
        if (format === 'json') {
            return JSON.stringify(this.events, null, 2);
        }

        // CSV format
        const headers = ['id', 'timestamp', 'userId', 'tenantId', 'action', 'resource', 'result', 'ipAddress'];
        const rows = this.events.map(e => [
            e.id,
            new Date(e.timestamp).toISOString(),
            e.userId,
            e.tenantId,
            e.action,
            e.resource,
            e.result,
            e.ipAddress,
        ]);

        return [
            headers.join(','),
            ...rows.map(r => r.join(',')),
        ].join('\n');
    }

    /**
     * Get events for user
     */
    async getEventsForUser(userId: string, limit: number = 100): Promise<AuditEvent[]> {
        return this.events
            .filter(e => e.userId === userId)
            .sort((a, b) => b.timestamp - a.timestamp)
            .slice(0, limit);
    }

    /**
     * Get events for tenant
     */
    async getEventsForTenant(tenantId: string, limit: number = 1000): Promise<AuditEvent[]> {
        return this.events
            .filter(e => e.tenantId === tenantId)
            .sort((a, b) => b.timestamp - a.timestamp)
            .slice(0, limit);
    }
}





















