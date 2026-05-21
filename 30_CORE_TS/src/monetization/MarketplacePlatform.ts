/**
 * KAIRON - Marketplace & Monetization Platform
 * Revenue sharing and marketplace for billion-dollar valuation
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';
import { V } from '../types';
import { StripePaymentProcessor, createTestStripeProcessor } from './StripePaymentProcessor';

export interface PaymentMethod {
    id: string;
    type: 'credit_card' | 'bank_transfer' | 'crypto' | 'paypal';
    details: Record<string, any>;
    status: 'active' | 'inactive';
    stripePaymentMethodId?: string; // Stripe payment method ID
}

export interface Transaction {
    id: string;
    type: 'purchase' | 'subscription' | 'refund' | 'payout';
    amount: number;
    currency: string;
    status: 'pending' | 'completed' | 'failed' | 'refunded';
    payerId: string;
    payeeId?: string;
    itemId?: string;
    itemType?: 'extension' | 'integration' | 'subscription';
    timestamp: number;
    metadata?: Record<string, any>;
    stripePaymentIntentId?: string; // Stripe payment intent ID
}

export interface RevenueShare {
    developerId: string;
    extensionId: string;
    totalRevenue: number;
    platformFee: number; // 30% platform fee
    developerRevenue: number; // 70% to developer
    transactions: number;
    lastPayout: number;
}

export interface Subscription {
    id: string;
    userId: string;
    planId: string;
    plan: SubscriptionPlan;
    status: 'active' | 'cancelled' | 'expired';
    startDate: number;
    endDate: number;
    billingCycle: 'monthly' | 'annual';
    price: number;
    currency: string;
    autoRenew: boolean;
    paymentMethodId: string;
    stripeSubscriptionId?: string; // Stripe subscription ID
}

export interface SubscriptionPlan {
    id: string;
    name: string;
    price: number;
    currency: string;
    billingCycle: 'monthly' | 'annual';
    features: string[];
    limits: {
        extensions: number;
        integrations: number;
        nodes: number;
        storage: number;
    };
    stripePriceId?: string; // Stripe price ID for this plan
}

/**
 * Marketplace & Monetization Platform
 * 
 * Creates revenue streams and platform ecosystem:
 * - Payment processing (Stripe integration)
 * - Revenue sharing (70/30 split)
 * - Subscription management
 * - Usage-based billing
 * - Developer revenue dashboard
 */
export class MarketplacePlatform {
    private node: HardenedKaironNode;
    private transactions: Map<string, Transaction>;
    private revenueShares: Map<string, RevenueShare>;
    private subscriptions: Map<string, Subscription>;
    private paymentMethods: Map<string, PaymentMethod>;
    private subscriptionPlans: Map<string, SubscriptionPlan>;
    private stripeProcessor: StripePaymentProcessor;

    // Platform fee: 30%
    private readonly PLATFORM_FEE = 0.30;
    private readonly DEVELOPER_SHARE = 0.70;

    constructor(node: HardenedKaironNode, stripeProcessor?: StripePaymentProcessor) {
        this.node = node;
        this.transactions = new Map();
        this.revenueShares = new Map();
        this.subscriptions = new Map();
        this.paymentMethods = new Map();
        this.subscriptionPlans = new Map();
        this.stripeProcessor = stripeProcessor || createTestStripeProcessor();
        this.initializePlans();
    }

    /**
     * Initialize subscription plans
     */
    private initializePlans(): void {
        const plans: SubscriptionPlan[] = [
            {
                id: 'free',
                name: 'Free',
                price: 0,
                currency: 'USD',
                billingCycle: 'monthly',
                features: ['Basic features', 'Community support'],
                limits: {
                    extensions: 10,
                    integrations: 5,
                    nodes: 5,
                    storage: 100 * 1024 * 1024 // 100MB
                }
            },
            {
                id: 'starter',
                name: 'Starter',
                price: 99,
                currency: 'USD',
                billingCycle: 'monthly',
                features: ['All free features', 'Priority support', 'More extensions'],
                limits: {
                    extensions: 100,
                    integrations: 20,
                    nodes: 50,
                    storage: 10 * 1024 * 1024 * 1024 // 10GB
                }
            },
            {
                id: 'professional',
                name: 'Professional',
                price: 499,
                currency: 'USD',
                billingCycle: 'monthly',
                features: ['All starter features', 'Advanced analytics', 'Custom integrations'],
                limits: {
                    extensions: 1000,
                    integrations: 100,
                    nodes: 500,
                    storage: 100 * 1024 * 1024 * 1024 // 100GB
                }
            },
            {
                id: 'enterprise',
                name: 'Enterprise',
                price: 4999,
                currency: 'USD',
                billingCycle: 'monthly',
                features: ['All professional features', 'Dedicated support', 'SLA', 'Compliance'],
                limits: {
                    extensions: 10000,
                    integrations: 1000,
                    nodes: 10000,
                    storage: 10 * 1024 * 1024 * 1024 * 1024 // 10TB
                }
            }
        ];

        for (const plan of plans) {
            this.subscriptionPlans.set(plan.id, plan);
        }
    }

    /**
     * Process payment using Stripe
     */
    async processPayment(
        payerId: string,
        amount: number,
        currency: string,
        itemId: string,
        itemType: 'extension' | 'integration' | 'subscription',
        paymentMethodId: string
    ): Promise<Transaction> {
        const paymentMethod = this.paymentMethods.get(paymentMethodId);
        if (!paymentMethod || paymentMethod.status !== 'active') {
            throw new Error('Payment method not found or inactive');
        }

        const transactionId = this.generateTransactionId();

        // Create Stripe payment intent
        const paymentIntent = await this.stripeProcessor.createPaymentIntent(
            amount,
            payerId,
            {
                itemId,
                itemType,
                transactionId
            }
        );

        // Confirm payment (in production, this would be done client-side)
        const confirmedIntent = await this.stripeProcessor.confirmPayment(paymentIntent.id);

        const transaction: Transaction = {
            id: transactionId,
            type: 'purchase',
            amount,
            currency,
            status: confirmedIntent.status === 'succeeded' ? 'completed' : 'failed',
            payerId,
            itemId,
            itemType,
            timestamp: Date.now(),
            stripePaymentIntentId: paymentIntent.id
        };

        this.transactions.set(transactionId, transaction);

        // Handle revenue sharing for extensions/integrations
        if (transaction.status === 'completed' && (itemType === 'extension' || itemType === 'integration')) {
            await this.handleRevenueShare(payerId, itemId, amount, currency);
        }

        // Store transaction
        await this.node.set(`transactions.${transactionId}`, V.map({
            id: V.scalar(transactionId),
            amount: V.scalar(amount),
            currency: V.scalar(currency),
            status: V.scalar(transaction.status),
            timestamp: V.scalar(transaction.timestamp),
            stripePaymentIntentId: V.scalar(paymentIntent.id)
        }));

        return transaction;
    }

    /**
     * Handle revenue sharing
     */
    private async handleRevenueShare(
        buyerId: string,
        itemId: string,
        amount: number,
        currency: string
    ): Promise<void> {
        // Get developer ID from item (would be stored in extension/integration metadata)
        const developerId = `dev-${itemId}`; // Simplified

        const shareKey = `${developerId}-${itemId}`;
        let revenueShare = this.revenueShares.get(shareKey);

        if (!revenueShare) {
            revenueShare = {
                developerId,
                extensionId: itemId,
                totalRevenue: 0,
                platformFee: 0,
                developerRevenue: 0,
                transactions: 0,
                lastPayout: 0
            };
            this.revenueShares.set(shareKey, revenueShare);
        }

        // Calculate revenue share
        const platformFee = amount * this.PLATFORM_FEE;
        const developerRevenue = amount * this.DEVELOPER_SHARE;

        revenueShare.totalRevenue += amount;
        revenueShare.platformFee += platformFee;
        revenueShare.developerRevenue += developerRevenue;
        revenueShare.transactions++;

        // Store revenue share
        await this.node.set(`revenue-shares.${shareKey}`, V.map({
            developerId: V.scalar(developerId),
            extensionId: V.scalar(itemId),
            totalRevenue: V.scalar(revenueShare.totalRevenue),
            platformFee: V.scalar(revenueShare.platformFee),
            developerRevenue: V.scalar(revenueShare.developerRevenue),
            transactions: V.scalar(revenueShare.transactions)
        }));
    }

    /**
     * Create subscription
     */
    async createSubscription(
        userId: string,
        planId: string,
        paymentMethodId: string,
        billingCycle: 'monthly' | 'annual' = 'monthly'
    ): Promise<Subscription> {
        const plan = this.subscriptionPlans.get(planId);
        if (!plan) {
            throw new Error('Plan not found');
        }

        const price = billingCycle === 'annual' ? plan.price * 10 : plan.price; // 10 months for annual

        const subscriptionId = this.generateSubscriptionId();
        const now = Date.now();
        const endDate = billingCycle === 'monthly'
            ? now + 30 * 24 * 60 * 60 * 1000
            : now + 365 * 24 * 60 * 60 * 1000;

        // Process payment
        await this.processPayment(
            userId,
            price,
            plan.currency,
            planId,
            'subscription',
            paymentMethodId
        );

        const subscription: Subscription = {
            id: subscriptionId,
            userId,
            planId,
            plan: { ...plan, billingCycle },
            status: 'active',
            startDate: now,
            endDate,
            billingCycle,
            price,
            currency: plan.currency,
            autoRenew: true,
            paymentMethodId
        };

        this.subscriptions.set(subscriptionId, subscription);

        // Store subscription
        await this.node.set(`subscriptions.${subscriptionId}`, V.map({
            id: V.scalar(subscriptionId),
            userId: V.scalar(userId),
            planId: V.scalar(planId),
            status: V.scalar(subscription.status),
            price: V.scalar(price),
            currency: V.scalar(plan.currency)
        }));

        return subscription;
    }

    /**
     * Process usage-based billing
     */
    async processUsageBilling(
        userId: string,
        usage: {
            operations?: number;
            storage?: number;
            bandwidth?: number;
            apiCalls?: number;
        },
        rates: {
            operations?: number;
            storage?: number;
            bandwidth?: number;
            apiCalls?: number;
        }
    ): Promise<Transaction> {
        let totalAmount = 0;

        if (usage.operations && rates.operations) {
            totalAmount += usage.operations * rates.operations;
        }
        if (usage.storage && rates.storage) {
            totalAmount += usage.storage * rates.storage;
        }
        if (usage.bandwidth && rates.bandwidth) {
            totalAmount += usage.bandwidth * rates.bandwidth;
        }
        if (usage.apiCalls && rates.apiCalls) {
            totalAmount += usage.apiCalls * rates.apiCalls;
        }

        // Get user's payment method
        const paymentMethodId = `pm-${userId}`; // Simplified

        return this.processPayment(
            userId,
            totalAmount,
            'USD',
            'usage',
            'subscription',
            paymentMethodId
        );
    }

    /**
     * Payout to developer
     */
    async payoutToDeveloper(developerId: string, minimumPayout: number = 100): Promise<{
        success: boolean;
        amount: number;
        transactionId?: string;
    }> {
        // Get all revenue shares for developer
        const developerShares = Array.from(this.revenueShares.values())
            .filter(rs => rs.developerId === developerId);

        const totalRevenue = developerShares.reduce(
            (sum, rs) => sum + rs.developerRevenue,
            0
        );

        if (totalRevenue < minimumPayout) {
            return {
                success: false,
                amount: totalRevenue
            };
        }

        // Process payout (would integrate with payment processor)
        const transactionId = this.generateTransactionId();
        const transaction: Transaction = {
            id: transactionId,
            type: 'payout',
            amount: totalRevenue,
            currency: 'USD',
            status: 'completed',
            payerId: 'platform',
            payeeId: developerId,
            timestamp: Date.now()
        };

        this.transactions.set(transactionId, transaction);

        // Reset revenue shares
        for (const share of developerShares) {
            share.developerRevenue = 0;
            share.lastPayout = Date.now();
        }

        return {
            success: true,
            amount: totalRevenue,
            transactionId
        };
    }

    /**
     * Get developer revenue dashboard
     */
    getDeveloperRevenue(developerId: string): {
        totalRevenue: number;
        platformFees: number;
        developerRevenue: number;
        pendingPayout: number;
        transactions: number;
        revenueShares: RevenueShare[];
    } {
        const developerShares = Array.from(this.revenueShares.values())
            .filter(rs => rs.developerId === developerId);

        const totalRevenue = developerShares.reduce((sum, rs) => sum + rs.totalRevenue, 0);
        const platformFees = developerShares.reduce((sum, rs) => sum + rs.platformFee, 0);
        const developerRevenue = developerShares.reduce((sum, rs) => sum + rs.developerRevenue, 0);
        const transactions = developerShares.reduce((sum, rs) => sum + rs.transactions, 0);

        return {
            totalRevenue,
            platformFees,
            developerRevenue,
            pendingPayout: developerRevenue,
            transactions,
            revenueShares: developerShares
        };
    }

    /**
     * Get marketplace metrics
     */
    getMarketplaceMetrics(): {
        totalTransactions: number;
        totalRevenue: number;
        platformRevenue: number;
        developerPayouts: number;
        activeSubscriptions: number;
        mrr: number;
        arr: number;
    } {
        const transactions = Array.from(this.transactions.values());
        const completedTransactions = transactions.filter(t => t.status === 'completed');
        const totalRevenue = completedTransactions.reduce((sum, t) => sum + t.amount, 0);

        const revenueShares = Array.from(this.revenueShares.values());
        const platformRevenue = revenueShares.reduce((sum, rs) => sum + rs.platformFee, 0);
        const developerPayouts = revenueShares.reduce((sum, rs) => sum + rs.developerRevenue, 0);

        const subscriptions = Array.from(this.subscriptions.values());
        const activeSubscriptions = subscriptions.filter(s => s.status === 'active');
        const mrr = activeSubscriptions.reduce((sum, s) => {
            if (s.billingCycle === 'monthly') {
                return sum + s.price;
            } else {
                return sum + (s.price / 12); // Annual to monthly
            }
        }, 0);
        const arr = mrr * 12;

        return {
            totalTransactions: transactions.length,
            totalRevenue,
            platformRevenue,
            developerPayouts,
            activeSubscriptions: activeSubscriptions.length,
            mrr,
            arr
        };
    }

    private generateTransactionId(): string {
        return `txn-${Date.now()}-${Math.random().toString(36).substring(2, 9)}`;
    }

    private generateSubscriptionId(): string {
        return `sub-${Date.now()}-${Math.random().toString(36).substring(2, 9)}`;
    }
}




















