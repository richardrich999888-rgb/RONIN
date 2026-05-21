/**
 * KAIRON - Legal Evidence
 * Tamper-proof evidence preservation
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { createHash } from 'crypto';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface EvidenceRecord {
    id: string;
    timestamp: number;
    description: string;
    data: any;
    hash: string;
    chain: string; // Hash of previous evidence
}

export interface EvidenceChain {
    records: EvidenceRecord[];
    hash: string;
}

// ═══════════════════════════════════════════════════════════════════════════════
// LEGAL EVIDENCE
// ═══════════════════════════════════════════════════════════════════════════════

export class LegalEvidence {
    private chain: EvidenceRecord[] = [];

    /**
     * Create evidence record
     */
    createEvidence(description: string, data: any): EvidenceRecord {
        const id = `evidence-${Date.now()}-${Math.random().toString(36).substr(2, 9)}`;
        const timestamp = Date.now();

        // Get previous chain hash
        const chain = this.chain.length > 0
            ? this.chain[this.chain.length - 1].hash
            : '0';

        // Create hash
        const canonical = JSON.stringify({ id, timestamp, description, data, chain });
        const hash = createHash('sha256').update(canonical).digest('hex');

        const evidence: EvidenceRecord = {
            id,
            timestamp,
            description,
            data,
            hash,
            chain
        };

        this.chain.push(evidence);
        return evidence;
    }

    /**
     * Verify evidence integrity
     */
    verifyEvidence(evidenceId: string): { valid: boolean; reason?: string } {
        const index = this.chain.findIndex(e => e.id === evidenceId);
        if (index === -1) {
            return { valid: false, reason: 'Evidence not found' };
        }

        const evidence = this.chain[index];

        // Recompute hash
        const canonical = JSON.stringify({
            id: evidence.id,
            timestamp: evidence.timestamp,
            description: evidence.description,
            data: evidence.data,
            chain: evidence.chain
        });
        const computedHash = createHash('sha256').update(canonical).digest('hex');

        if (computedHash !== evidence.hash) {
            return { valid: false, reason: 'Hash mismatch - evidence tampered' };
        }

        // Verify chain
        if (index > 0) {
            const previous = this.chain[index - 1];
            if (evidence.chain !== previous.hash) {
                return { valid: false, reason: 'Chain broken - sequence violated' };
            }
        }

        return { valid: true };
    }

    /**
     * Verify entire chain
     */
    verifyChain(): { valid: boolean; brokenAt?: number } {
        for (let i = 0; i < this.chain.length; i++) {
            const result = this.verifyEvidence(this.chain[i].id);
            if (!result.valid) {
                return { valid: false, brokenAt: i };
            }
        }

        return { valid: true };
    }

    /**
     * Export evidence chain
     */
    exportChain(): EvidenceChain {
        const canonical = JSON.stringify(this.chain);
        const hash = createHash('sha256').update(canonical).digest('hex');

        return {
            records: [...this.chain],
            hash
        };
    }

    /**
     * Import and verify evidence chain
     */
    importChain(exported: EvidenceChain): { valid: boolean; reason?: string } {
        // Verify export hash
        const canonical = JSON.stringify(exported.records);
        const computedHash = createHash('sha256').update(canonical).digest('hex');

        if (computedHash !== exported.hash) {
            return { valid: false, reason: 'Export hash mismatch - chain tampered' };
        }

        // Temp chain for verification
        const tempChain = this.chain;
        this.chain = exported.records;

        const verifyResult = this.verifyChain();
        if (!verifyResult.valid) {
            this.chain = tempChain; // Restore
            return { valid: false, reason: 'Chain verification failed' };
        }

        return { valid: true };
    }

    /**
     * Get evidence
     */
    getEvidence(evidenceId: string): EvidenceRecord | undefined {
        return this.chain.find(e => e.id === evidenceId);
    }

    /**
     * Get chain length
     */
    getChainLength(): number {
        return this.chain.length;
    }
}
