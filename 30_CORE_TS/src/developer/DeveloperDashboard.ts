/**
 * KAIRON - Developer Analytics Dashboard
 * Server-side logic for usage tracking, API keys, and billing.
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

export interface UsageMetrics {
    computeUnits: number;
    storageBytes: number;
    syncEvents: number;
    activeRooms: number;
}

export interface DeveloperProfile {
    id: string;
    apiKey: string;
    tier: 'free' | 'starter' | 'professional' | 'enterprise';
    usage: UsageMetrics;
}

export class DeveloperDashboard {
    private profiles: Map<string, DeveloperProfile> = new Map();

    /**
     * Register a new developer profile
     */
    registerDeveloper(id: string, tier: DeveloperProfile['tier'] = 'free'): DeveloperProfile {
        const profile: DeveloperProfile = {
            id,
            apiKey: `pk_${crypto.randomUUID().replace(/-/g, '')}`,
            tier,
            usage: { computeUnits: 0, storageBytes: 0, syncEvents: 0, activeRooms: 0 }
        };
        this.profiles.set(id, profile);
        return profile;
    }

    /**
     * Record usage for a specific developer
     */
    recordUsage(id: string, metric: keyof UsageMetrics, amount: number) {
        const profile = this.profiles.get(id);
        if (profile) {
            profile.usage[metric] += amount;
        }
    }

    /**
     * Generate a billing summary (integration with Stripe logic)
     */
    getBillingSummary(id: string) {
        const profile = this.profiles.get(id);
        if (!profile) return null;

        // Simple pricing logic
        const basePrice = { free: 0, starter: 29, professional: 99, enterprise: 499 }[profile.tier];
        const overage = (profile.usage.computeUnits > 1000 ? (profile.usage.computeUnits - 1000) * 0.01 : 0);

        return {
            total: basePrice + overage,
            currency: 'USD',
            dueDate: new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString()
        };
    }
}
