/**
 * D-ChronoLattice - TemporalAudit (RFC 0004 Section 8)
 * Immutable audit logging for all temporal actions.
 */

import { TemporalCapability } from './TemporalPolicyEngine';

export interface AuditRecord {
    id: string;
    timestamp: number;
    principalId: string;
    capability: TemporalCapability;
    description: string;
    result: 'ALLOWED' | 'DENIED';
    prevHash: string;
}

export class TemporalAudit {
    private head: string = '00000000'; // Genesis hash
    private logs: AuditRecord[] = [];

    async log(
        principalId: string,
        capability: TemporalCapability,
        description: string,
        result: 'ALLOWED' | 'DENIED'
    ): Promise<void> {

        const recordProto = {
            timestamp: Date.now(),
            principalId,
            capability,
            description,
            result,
            prevHash: this.head
        };

        const buffer = new TextEncoder().encode(JSON.stringify(recordProto));
        const hashBuffer = await crypto.subtle.digest('SHA-256', buffer);
        const hash = Array.from(new Uint8Array(hashBuffer))
            .map(b => b.toString(16).padStart(2, '0'))
            .join('');

        const record: AuditRecord = { ...recordProto, id: hash };
        this.logs.push(record);
        this.head = hash;

        console.log(`[Audit] ${result}: ${principalId} invoked ${capability} - ${description} (Hash: ${hash.substring(0, 8)})`);
    }

    getLogs() {
        return this.logs;
    }
}
