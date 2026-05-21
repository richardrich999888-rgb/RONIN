/**
 * KAIRON - Enterprise SaaS Portal
 * Multi-tenant SaaS platform for billion-dollar valuation
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';
import { V } from '../types';

export interface Tenant {
    id: string;
    name: string;
    plan: SubscriptionPlan;
    createdAt: number;
    status: 'active' | 'suspended' | 'cancelled';
    billingEmail: string;
    usage: TenantUsage;
    limits: TenantLimits;
    features: TenantFeatures;
}

export type SubscriptionPlan = 'free' | 'starter' | 'professional' | 'enterprise' | 'custom';

export interface TenantUsage {
    operations: number;
    storage: number; // bytes
    bandwidth: number; // bytes
    nodes: number;
    extensions: number;
    integrations: number;
    apiCalls: number;
    lastReset: number;
}

export interface TenantLimits {
    maxOperations: number;
    maxStorage: number; // bytes
    maxBandwidth: number; // bytes per month
    maxNodes: number;
    maxExtensions: number;
    maxIntegrations: number;
    maxApiCalls: number; // per month
}

export interface TenantFeatures {
    sso: boolean;
    saml: boolean;
    customDomain: boolean;
    whiteLabel: boolean;
    prioritySupport: boolean;
    sla: number; // 99.9, 99.99, 99.999
    compliance: string[]; // GDPR, HIPAA, PCI-DSS, etc.
}

export interface Subscription {
    tenantId: string;
    plan: SubscriptionPlan;
    billingCycle: 'monthly' | 'annual';
    price: number;
    currency: string;
    startDate: number;
    endDate: number;
    autoRenew: boolean;
    paymentMethod?: string;
    status: 'active' | 'cancelled' | 'expired' | 'trial';
}

export interface BillingRecord {
    id: string;
    tenantId: string;
    amount: number;
    currency: string;
    period: { start: number; end: number };
    items: BillingItem[];
    status: 'pending' | 'paid' | 'failed' | 'refunded';
    invoiceId?: string;
    paidAt?: number;
}

export interface BillingItem {
    type: 'subscription' | 'usage' | 'overage' | 'addon';
    description: string;
    quantity: number;
    unitPrice: number;
    total: number;
}

/**
 * Enterprise SaaS Portal
 * 
 * Creates unassailable competitive moat through:
 * - Multi-tenant architecture
 * - Subscription management
 * - Usage metering
 * - Enterprise features
 * - High switching costs
 */
export class SaaSPortal {
    private tenants: Map<string, Tenant>;
    private subscriptions: Map<string, Subscription>;
    private billingRecords: Map<string, BillingRecord[]>;
    private nodes: Map<string, HardenedKaironNode>;
    private baseNode: HardenedKaironNode;

    constructor(baseNode: HardenedKaironNode) {
        this.tenants = new Map();
        this.subscriptions = new Map();
        this.billingRecords = new Map();
        this.nodes = new Map();
        this.baseNode = baseNode;
    }

    /**
     * Create new tenant
     */
    async createTenant(
        name: string,
        plan: SubscriptionPlan,
        billingEmail: string,
        features?: Partial<TenantFeatures>
    ): Promise<Tenant> {
        const tenantId = this.generateTenantId(name);
        
        const tenant: Tenant = {
            id: tenantId,
            name,
            plan,
            createdAt: Date.now(),
            status: 'active',
            billingEmail,
            usage: {
                operations: 0,
                storage: 0,
                bandwidth: 0,
                nodes: 0,
                extensions: 0,
                integrations: 0,
                apiCalls: 0,
                lastReset: Date.now()
            },
            limits: this.getPlanLimits(plan),
            features: {
                sso: plan === 'enterprise' || plan === 'custom',
                saml: plan === 'enterprise' || plan === 'custom',
                customDomain: plan === 'enterprise' || plan === 'custom',
                whiteLabel: plan === 'custom',
                prioritySupport: plan === 'professional' || plan === 'enterprise' || plan === 'custom',
                sla: plan === 'free' ? 99.9 : plan === 'starter' ? 99.9 : plan === 'professional' ? 99.99 : 99.999,
                compliance: plan === 'enterprise' || plan === 'custom' ? ['GDPR', 'SOC2'] : [],
                ...features
            }
        };

        this.tenants.set(tenantId, tenant);

        // Create subscription
        const subscription = this.createSubscription(tenantId, plan);
        this.subscriptions.set(tenantId, subscription);

        // Initialize billing records
        this.billingRecords.set(tenantId, []);

        // Create tenant node
        const tenantNode = await this.createTenantNode(tenantId);
        this.nodes.set(tenantId, tenantNode);

        return tenant;
    }

    /**
     * Get tenant
     */
    getTenant(tenantId: string): Tenant | undefined {
        return this.tenants.get(tenantId);
    }

    /**
     * Update tenant usage
     */
    async recordUsage(
        tenantId: string,
        usage: Partial<TenantUsage>
    ): Promise<void> {
        const tenant = this.tenants.get(tenantId);
        if (!tenant) {
            throw new Error('Tenant not found');
        }

        // Update usage
        Object.assign(tenant.usage, usage);

        // Check limits
        this.checkLimits(tenant);

        // Store usage
        await this.baseNode.set(`tenants.${tenantId}.usage`, V.map({
            operations: V.scalar(tenant.usage.operations),
            storage: V.scalar(tenant.usage.storage),
            bandwidth: V.scalar(tenant.usage.bandwidth),
            nodes: V.scalar(tenant.usage.nodes),
            extensions: V.scalar(tenant.usage.extensions),
            integrations: V.scalar(tenant.usage.integrations),
            apiCalls: V.scalar(tenant.usage.apiCalls),
            lastReset: V.scalar(tenant.usage.lastReset)
        }));
    }

    /**
     * Check if tenant exceeds limits
     */
    private checkLimits(tenant: Tenant): void {
        const limits = tenant.limits;
        const usage = tenant.usage;

        if (usage.operations > limits.maxOperations) {
            throw new Error(`Tenant ${tenant.id} exceeded operation limit: ${usage.operations} > ${limits.maxOperations}`);
        }

        if (usage.storage > limits.maxStorage) {
            throw new Error(`Tenant ${tenant.id} exceeded storage limit: ${usage.storage} > ${limits.maxStorage}`);
        }

        if (usage.bandwidth > limits.maxBandwidth) {
            throw new Error(`Tenant ${tenant.id} exceeded bandwidth limit: ${usage.bandwidth} > ${limits.maxBandwidth}`);
        }

        if (usage.nodes > limits.maxNodes) {
            throw new Error(`Tenant ${tenant.id} exceeded node limit: ${usage.nodes} > ${limits.maxNodes}`);
        }
    }

    /**
     * Get plan limits
     */
    private getPlanLimits(plan: SubscriptionPlan): TenantLimits {
        switch (plan) {
            case 'free':
                return {
                    maxOperations: 10000,
                    maxStorage: 100 * 1024 * 1024, // 100MB
                    maxBandwidth: 1 * 1024 * 1024 * 1024, // 1GB/month
                    maxNodes: 5,
                    maxExtensions: 10,
                    maxIntegrations: 5,
                    maxApiCalls: 10000
                };
            case 'starter':
                return {
                    maxOperations: 100000,
                    maxStorage: 10 * 1024 * 1024 * 1024, // 10GB
                    maxBandwidth: 100 * 1024 * 1024 * 1024, // 100GB/month
                    maxNodes: 50,
                    maxExtensions: 100,
                    maxIntegrations: 20,
                    maxApiCalls: 100000
                };
            case 'professional':
                return {
                    maxOperations: 1000000,
                    maxStorage: 100 * 1024 * 1024 * 1024, // 100GB
                    maxBandwidth: 1 * 1024 * 1024 * 1024 * 1024, // 1TB/month
                    maxNodes: 500,
                    maxExtensions: 1000,
                    maxIntegrations: 100,
                    maxApiCalls: 1000000
                };
            case 'enterprise':
                return {
                    maxOperations: 10000000,
                    maxStorage: 10 * 1024 * 1024 * 1024 * 1024, // 10TB
                    maxBandwidth: 100 * 1024 * 1024 * 1024 * 1024, // 100TB/month
                    maxNodes: 10000,
                    maxExtensions: 10000,
                    maxIntegrations: 1000,
                    maxApiCalls: 10000000
                };
            case 'custom':
                return {
                    maxOperations: Infinity,
                    maxStorage: Infinity,
                    maxBandwidth: Infinity,
                    maxNodes: Infinity,
                    maxExtensions: Infinity,
                    maxIntegrations: Infinity,
                    maxApiCalls: Infinity
                };
        }
    }

    /**
     * Create subscription
     */
    private createSubscription(tenantId: string, plan: SubscriptionPlan): Subscription {
        const prices = {
            free: 0,
            starter: 99,
            professional: 499,
            enterprise: 4999,
            custom: 0 // Custom pricing
        };

        return {
            tenantId,
            plan,
            billingCycle: 'monthly',
            price: prices[plan],
            currency: 'USD',
            startDate: Date.now(),
            endDate: Date.now() + 30 * 24 * 60 * 60 * 1000, // 30 days
            autoRenew: true,
            status: 'active'
        };
    }

    /**
     * Create tenant node
     */
    private async createTenantNode(tenantId: string): Promise<HardenedKaironNode> {
        // Create isolated node for tenant
        const node = new HardenedKaironNode({
            nodeId: `tenant-${tenantId}`,
            identity: {
                id: `tenant-${tenantId}-identity`,
                publicKey: `pk-tenant-${tenantId}`,
                name: `Tenant ${tenantId}`,
                claims: new Map([['tenantId', tenantId]])
            },
            enableProofs: true,
            enableSelfHealing: true,
            enableMDCR: true,
            enableML: true,
            enableSigning: false,
            enableRateLimiting: true,
            maxOperationsPerSecond: 1000,
            maxOperationsPerMinute: 10000
        });

        return node;
    }

    /**
     * Get tenant node
     */
    getTenantNode(tenantId: string): HardenedKaironNode | undefined {
        return this.nodes.get(tenantId);
    }

    /**
     * Generate billing record
     */
    async generateBilling(tenantId: string, period: { start: number; end: number }): Promise<BillingRecord> {
        const tenant = this.tenants.get(tenantId);
        const subscription = this.subscriptions.get(tenantId);

        if (!tenant || !subscription) {
            throw new Error('Tenant or subscription not found');
        }

        const items: BillingItem[] = [];

        // Subscription fee
        items.push({
            type: 'subscription',
            description: `${subscription.plan} plan`,
            quantity: 1,
            unitPrice: subscription.price,
            total: subscription.price
        });

        // Usage overages
        const limits = tenant.limits;
        const usage = tenant.usage;

        if (usage.operations > limits.maxOperations * 0.9) {
            const overage = usage.operations - limits.maxOperations * 0.9;
            items.push({
                type: 'overage',
                description: 'Operation overage',
                quantity: overage,
                unitPrice: 0.001, // $0.001 per operation
                total: overage * 0.001
            });
        }

        if (usage.storage > limits.maxStorage * 0.9) {
            const overage = usage.storage - limits.maxStorage * 0.9;
            items.push({
                type: 'overage',
                description: 'Storage overage',
                quantity: overage,
                unitPrice: 0.0000001, // $0.0000001 per byte
                total: overage * 0.0000001
            });
        }

        const total = items.reduce((sum, item) => sum + item.total, 0);

        const billingRecord: BillingRecord = {
            id: `billing-${tenantId}-${period.start}`,
            tenantId,
            amount: total,
            currency: subscription.currency,
            period,
            items,
            status: 'pending'
        };

        const records = this.billingRecords.get(tenantId) || [];
        records.push(billingRecord);
        this.billingRecords.set(tenantId, records);

        return billingRecord;
    }

    /**
     * Get tenant metrics
     */
    getTenantMetrics(tenantId: string): {
        tenant: Tenant;
        subscription: Subscription;
        billingHistory: BillingRecord[];
        totalSpent: number;
        usagePercentage: {
            operations: number;
            storage: number;
            bandwidth: number;
        };
    } {
        const tenant = this.tenants.get(tenantId);
        const subscription = this.subscriptions.get(tenantId);
        const billingHistory = this.billingRecords.get(tenantId) || [];

        if (!tenant || !subscription) {
            throw new Error('Tenant not found');
        }

        const totalSpent = billingHistory
            .filter(b => b.status === 'paid')
            .reduce((sum, b) => sum + b.amount, 0);

        const limits = tenant.limits;
        const usage = tenant.usage;

        return {
            tenant,
            subscription,
            billingHistory,
            totalSpent,
            usagePercentage: {
                operations: (usage.operations / limits.maxOperations) * 100,
                storage: (usage.storage / limits.maxStorage) * 100,
                bandwidth: (usage.bandwidth / limits.maxBandwidth) * 100
            }
        };
    }

    /**
     * Get all tenants
     */
    getAllTenants(): Tenant[] {
        return Array.from(this.tenants.values());
    }

    /**
     * Get SaaS metrics
     */
    getSaaSMetrics(): {
        totalTenants: number;
        activeTenants: number;
        totalMRR: number;
        totalARR: number;
        byPlan: Record<SubscriptionPlan, number>;
        averageRevenuePerTenant: number;
    } {
        const tenants = Array.from(this.tenants.values());
        const activeTenants = tenants.filter(t => t.status === 'active');
        const subscriptions = Array.from(this.subscriptions.values())
            .filter(s => s.status === 'active');

        const totalMRR = subscriptions.reduce((sum, s) => sum + s.price, 0);
        const totalARR = totalMRR * 12;

        const byPlan: Record<SubscriptionPlan, number> = {
            free: 0,
            starter: 0,
            professional: 0,
            enterprise: 0,
            custom: 0
        };

        subscriptions.forEach(s => {
            byPlan[s.plan]++;
        });

        return {
            totalTenants: tenants.length,
            activeTenants: activeTenants.length,
            totalMRR,
            totalARR,
            byPlan,
            averageRevenuePerTenant: activeTenants.length > 0 ? totalMRR / activeTenants.length : 0
        };
    }

    private generateTenantId(name: string): string {
        const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
        const timestamp = Date.now();
        return `${slug}-${timestamp}`;
    }
}




















