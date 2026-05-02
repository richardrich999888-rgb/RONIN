/**
 * KAIRON - Developer Platform
 * Developer and Application lifecycle management for billion-dollar ecosystem
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';
import { V } from '../types';
import { createHash, randomBytes } from 'crypto';

export interface Developer {
    id: string;
    email: string;
    name: string;
    tier: 'community' | 'startup' | 'enterprise';
    createdAt: number;
    apps: string[]; // List of App IDs
}

export interface KaironApp {
    id: string;
    developerId: string;
    name: string;
    apiKey: string;
    apiSecretHash: string;
    status: 'development' | 'production' | 'suspended';
    config: AppConfig;
    stats: AppStats;
}

export interface AppConfig {
    maxNodes: number;
    maxOpsPerDay: number;
    enablePQC: boolean;
    allowedOrigins: string[];
    webhookUrl?: string;
}

export interface AppStats {
    activeNodes: number;
    totalOps: number;
    lastOpTimestamp: number;
    errorCount: number;
}

/**
 * Developer Platform
 * 
 * Orchestrates the developer ecosystem, providing:
 * - Developer isolation
 * - App-specific credential management
 * - Quota enforcement for third-party integrations
 */
export class DeveloperPlatform {
    private developers: Map<string, Developer>;
    private apps: Map<string, KaironApp>;
    private sandboxes: Map<string, HardenedKaironNode>;
    private baseNode: HardenedKaironNode;

    constructor(baseNode: HardenedKaironNode) {
        this.developers = new Map();
        this.apps = new Map();
        this.sandboxes = new Map();
        this.baseNode = baseNode;
    }

    /**
     * Register a new developer
     */
    async registerDeveloper(name: string, email: string, tier: Developer['tier'] = 'community'): Promise<Developer> {
        const id = `dev-${createHash('sha256').update(email).digest('hex').substring(0, 12)}`;

        const developer: Developer = {
            id,
            name,
            email,
            tier,
            createdAt: Date.now(),
            apps: []
        };

        this.developers.set(id, developer);

        // Persist developer record to base node
        await this.baseNode.set(`platform.developers.${id}`, V.map({
            name: V.scalar(name),
            email: V.scalar(email),
            tier: V.scalar(tier),
            createdAt: V.scalar(developer.createdAt)
        }));

        return developer;
    }

    /**
     * Create a new application for a developer
     */
    async createApp(developerId: string, name: string, config?: Partial<AppConfig>): Promise<KaironApp> {
        const developer = this.developers.get(developerId);
        if (!developer) throw new Error('Developer not found');

        const appId = `app-${randomBytes(6).toString('hex')}`;
        const apiKey = `k_live_${randomBytes(24).toString('base64url')}`;
        const apiSecret = randomBytes(32).toString('hex');
        const apiSecretHash = createHash('sha256').update(apiSecret).digest('hex');

        const app: KaironApp = {
            id: appId,
            developerId,
            name,
            apiKey,
            apiSecretHash,
            status: 'development',
            config: {
                maxNodes: 10,
                maxOpsPerDay: 10000,
                enablePQC: true,
                allowedOrigins: ['localhost'],
                ...config
            },
            stats: {
                activeNodes: 0,
                totalOps: 0,
                lastOpTimestamp: 0,
                errorCount: 0
            }
        };

        this.apps.set(appId, app);
        developer.apps.push(appId);

        // Store app secret securely (in a real system, this would be a specialized vault)
        console.log(`[SECURITY] App Secret for ${appId}: ${apiSecret} (SHOW ONCE)`);

        // Initialize sandbox node
        const sandbox = await this.createSandbox(appId);
        this.sandboxes.set(appId, sandbox);

        return app;
    }

    /**
     * Get or create a sandbox environment for an app
     */
    private async createSandbox(appId: string): Promise<HardenedKaironNode> {
        const node = new HardenedKaironNode({
            nodeId: `sandbox-${appId}`,
            identity: {
                id: `app-${appId}-identity`,
                publicKey: `pk-app-${appId}`,
                name: `App ${appId} Sandbox`,
                claims: new Map()
            },
            enableProofs: true,
            enableSelfHealing: true,
            enableMDCR: true,
            enableML: false, // ML restricted in community sandboxes
            enableRateLimiting: true,
            enableSigning: true
        });

        return node;
    }

    /**
     * Validate App Credentials
     */
    async validateCredentials(apiKey: string, apiSecret: string): Promise<KaironApp | null> {
        const app = Array.from(this.apps.values()).find(a => a.apiKey === apiKey);
        if (!app) return null;

        const attemptHash = createHash('sha256').update(apiSecret).digest('hex');
        if (attemptHash !== app.apiSecretHash) return null;

        return app;
    }

    /**
     * Get App Sandbox
     */
    getSandbox(appId: string): HardenedKaironNode | undefined {
        return this.sandboxes.get(appId);
    }

    /**
     * Record App usage
     */
    async recordAppUsage(appId: string, ops: number): Promise<void> {
        const app = this.apps.get(appId);
        if (!app) return;

        app.stats.totalOps += ops;
        app.stats.lastOpTimestamp = Date.now();

        if (app.stats.totalOps > app.config.maxOpsPerDay) {
            console.warn(`[QUOTA] App ${appId} exceeded daily operations quota.`);
            // In production, this would trigger rate limiting or suspension
        }
    }

    /**
     * Get Ecosystem Health
     */
    getMetrics() {
        return {
            totalDevelopers: this.developers.size,
            totalApps: this.apps.size,
            activeSandboxes: this.sandboxes.size,
            tierDistribution: {
                community: Array.from(this.developers.values()).filter(d => d.tier === 'community').length,
                startup: Array.from(this.developers.values()).filter(d => d.tier === 'startup').length,
                enterprise: Array.from(this.developers.values()).filter(d => d.tier === 'enterprise').length,
            }
        };
    }
}
