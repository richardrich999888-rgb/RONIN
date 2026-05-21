/**
 * KAIRON - Audit Exporter
 * Export audit logs for compliance
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import * as fs from 'fs/promises';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface AuditEvent {
    timestamp: number;
    eventType: string;
    actor: string;
    resource: string;
    action: string;
    result: 'success' | 'failure';
    metadata?: Record<string, any>;
}

export interface AuditExportConfig {
    format: 'json' | 'csv' | 'syslog';
    startTime?: number;
    endTime?: number;
    filterEventTypes?: string[];
}

// ═══════════════════════════════════════════════════════════════════════════════
// AUDIT EXPORTER
// ═══════════════════════════════════════════════════════════════════════════════

export class AuditExporter {
    private events: AuditEvent[] = [];

    /**
     * Log audit event
     */
    logEvent(event: AuditEvent): void {
        this.events.push(event);
    }

    /**
     * Export to file
     */
    async exportToFile(outputPath: string, config: AuditExportConfig): Promise<number> {
        const filtered = this.filterEvents(config);

        let content: string;
        switch (config.format) {
            case 'json':
                content = JSON.stringify(filtered, null, 2);
                break;
            case 'csv':
                content = this.toCSV(filtered);
                break;
            case 'syslog':
                content = this.toSyslog(filtered);
                break;
            default:
                throw new Error(`Unsupported format: ${config.format}`);
        }

        await fs.writeFile(outputPath, content);
        return filtered.length;
    }

    /**
     * Filter events
     */
    private filterEvents(config: AuditExportConfig): AuditEvent[] {
        return this.events.filter(event => {
            // Time filter
            if (config.startTime && event.timestamp < config.startTime) {
                return false;
            }
            if (config.endTime && event.timestamp > config.endTime) {
                return false;
            }

            // Event type filter
            if (config.filterEventTypes && !config.filterEventTypes.includes(event.eventType)) {
                return false;
            }

            return true;
        });
    }

    /**
     * Convert to CSV format
     */
    private toCSV(events: AuditEvent[]): string {
        const header = 'timestamp,eventType,actor,resource,action,result';
        const rows = events.map(e =>
            `${e.timestamp},${e.eventType},${e.actor},${e.resource},${e.action},${e.result}`
        );
        return [header, ...rows].join('\n');
    }

    /**
     * Convert to Syslog format
     */
    private toSyslog(events: AuditEvent[]): string {
        return events.map(e => {
            const date = new Date(e.timestamp).toISOString();
            return `<14>1 ${date} kairon ${e.eventType} - - ${e.actor} ${e.action} ${e.resource} ${e.result}`;
        }).join('\n');
    }

    /**
     * Get events count
     */
    getEventCount(): number {
        return this.events.length;
    }

    /**
     * Clear old events
     */
    clearOldEvents(olderThan: number): number {
        const before = this.events.length;
        this.events = this.events.filter(e => e.timestamp > olderThan);
        return before - this.events.length;
    }
}
