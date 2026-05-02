/**
 * KAIRON - Retention Enforcer
 * Data retention policy enforcement
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface RetentionPolicy {
    name: string;
    retentionDays: number;
    applyTo: string[]; // key patterns
    action: 'delete' | 'archive' | 'anonymize';
}

export interface RetentionReport {
    policy: string;
    itemsProcessed: number;
    itemsDeleted: number;
    itemsArchived: number;
    itemsAnonymized: number;
}

// ═══════════════════════════════════════════════════════════════════════════════
// RETENTION ENFORCER
// ═══════════════════════════════════════════════════════════════════════════════

export class RetentionEnforcer {
    private policies: Map<string, RetentionPolicy> = new Map();

    /**
     * Add retention policy
     */
    addPolicy(policy: RetentionPolicy): void {
        this.policies.set(policy.name, policy);
    }

    /**
     * Apply retention policies
     */
    async applyPolicies(
        getData: (key: string) => Promise<{ value: any; timestamp: number } | null>,
        deleteData: (key: string) => Promise<void>,
        archiveData: (key: string, value: any) => Promise<void>,
        anonymizeData: (key: string) => Promise<void>,
        getAllKeys: () => Promise<string[]>
    ): Promise<RetentionReport[]> {
        const reports: RetentionReport[] = [];

        for (const [name, policy] of this.policies.entries()) {
            const report: RetentionReport = {
                policy: name,
                itemsProcessed: 0,
                itemsDeleted: 0,
                itemsArchived: 0,
                itemsAnonymized: 0
            };

            const keys = await getAllKeys();
            const cutoffTime = Date.now() - (policy.retentionDays * 24 * 60 * 60 * 1000);

            for (const key of keys) {
                // Check if key matches policy patterns
                if (!this.matchesPattern(key, policy.applyTo)) {
                    continue;
                }

                report.itemsProcessed++;

                const data = await getData(key);
                if (!data) {
                    continue;
                }

                // Check if data exceeds retention period
                if (data.timestamp < cutoffTime) {
                    switch (policy.action) {
                        case 'delete':
                            await deleteData(key);
                            report.itemsDeleted++;
                            break;
                        case 'archive':
                            await archiveData(key, data.value);
                            await deleteData(key);
                            report.itemsArchived++;
                            break;
                        case 'anonymize':
                            await anonymizeData(key);
                            report.itemsAnonymized++;
                            break;
                    }
                }
            }

            reports.push(report);
        }

        return reports;
    }

    /**
     * Check if key matches patterns
     */
    private matchesPattern(key: string, patterns: string[]): boolean {
        for (const pattern of patterns) {
            const regex = new RegExp(pattern.replace(/\*/g, '.*'));
            if (regex.test(key)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Get policy for key
     */
    getPolicyForKey(key: string): RetentionPolicy | null {
        for (const policy of this.policies.values()) {
            if (this.matchesPattern(key, policy.applyTo)) {
                return policy;
            }
        }
        return null;
    }
}
