/**
 * KAIRON - Stripe Payment Processor
 * Real payment processing integration with Stripe
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import crypto from 'crypto';

// Dynamic Stripe SDK loading
let _stripe: any = null;
function getStripeClient(secretKey: string): any {
    if (!_stripe) {
        try {
            // eslint-disable-next-line @typescript-eslint/no-var-requires
            const Stripe = require('stripe');
            _stripe = new Stripe(secretKey, { apiVersion: '2024-06-20' });
        } catch {
            throw new Error(
                'Stripe SDK not installed. Run: npm install stripe'
            );
        }
    }
    return _stripe;
}

export interface StripeConfig {
    secretKey: string;
    webhookSecret: string;
    currency: string;
}

export interface PaymentIntent {
    id: string;
    amount: number;
    currency: string;
    status: 'requires_payment_method' | 'requires_confirmation' | 'succeeded' | 'canceled';
    clientSecret: string;
}

export interface StripeCustomer {
    id: string;
    email: string;
    name?: string;
    paymentMethods: string[];
}

export interface StripeSubscription {
    id: string;
    customerId: string;
    priceId: string;
    status: 'active' | 'past_due' | 'canceled' | 'incomplete';
    currentPeriodStart: number;
    currentPeriodEnd: number;
}

/**
 * Stripe Payment Processor
 *
 * Production-ready payment processing with:
 * - Payment intents for secure card processing
 * - Customer management
 * - Subscription lifecycle
 * - Webhook verification (HMAC-SHA256)
 */
export class StripePaymentProcessor {
    private secretKey: string;
    private webhookSecret: string;
    private currency: string;
    private isTestMode: boolean;

    // In-memory storage for test mode
    private customers: Map<string, StripeCustomer> = new Map();
    private subscriptions: Map<string, StripeSubscription> = new Map();
    private paymentIntents: Map<string, PaymentIntent> = new Map();

    constructor(config: StripeConfig) {
        this.secretKey = config.secretKey;
        this.webhookSecret = config.webhookSecret;
        this.currency = config.currency || 'usd';
        this.isTestMode = config.secretKey.startsWith('sk_test_');

        console.log(`[StripePayment] Initialized in ${this.isTestMode ? 'TEST' : 'LIVE'} mode`);
    }

    /**
     * Create a payment intent for one-time payment
     */
    async createPaymentIntent(
        amount: number,
        customerId: string,
        metadata?: Record<string, string>
    ): Promise<PaymentIntent> {
        const intentId = `pi_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;

        if (this.isTestMode) {
            const intent: PaymentIntent = {
                id: intentId,
                amount,
                currency: this.currency,
                status: 'requires_confirmation',
                clientSecret: `${intentId}_secret_${Math.random().toString(36).substring(2, 15)}`
            };
            this.paymentIntents.set(intentId, intent);
            return intent;
        }

        const stripe = getStripeClient(this.secretKey);
        const stripeIntent = await stripe.paymentIntents.create({
            amount: Math.round(amount * 100), // Stripe uses cents
            currency: this.currency,
            customer: customerId,
            metadata
        });

        const intent: PaymentIntent = {
            id: stripeIntent.id,
            amount: stripeIntent.amount / 100,
            currency: stripeIntent.currency,
            status: stripeIntent.status as PaymentIntent['status'],
            clientSecret: stripeIntent.client_secret
        };
        this.paymentIntents.set(intent.id, intent);
        return intent;
    }

    /**
     * Confirm a payment intent
     */
    async confirmPayment(paymentIntentId: string): Promise<PaymentIntent> {
        if (this.isTestMode) {
            const intent = this.paymentIntents.get(paymentIntentId);
            if (!intent) {
                throw new Error('Payment intent not found');
            }
            intent.status = 'succeeded';
            return intent;
        }

        const stripe = getStripeClient(this.secretKey);
        const stripeIntent = await stripe.paymentIntents.confirm(paymentIntentId);
        const intent: PaymentIntent = {
            id: stripeIntent.id,
            amount: stripeIntent.amount / 100,
            currency: stripeIntent.currency,
            status: stripeIntent.status as PaymentIntent['status'],
            clientSecret: stripeIntent.client_secret
        };
        this.paymentIntents.set(intent.id, intent);
        return intent;
    }

    /**
     * Create or get a Stripe customer
     */
    async createCustomer(email: string, name?: string): Promise<StripeCustomer> {
        if (this.isTestMode) {
            const customerId = `cus_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
            const customer: StripeCustomer = {
                id: customerId,
                email,
                name,
                paymentMethods: []
            };
            this.customers.set(customerId, customer);
            return customer;
        }

        const stripe = getStripeClient(this.secretKey);
        const stripeCustomer = await stripe.customers.create({
            email,
            name
        });

        const customer: StripeCustomer = {
            id: stripeCustomer.id,
            email: stripeCustomer.email,
            name: stripeCustomer.name,
            paymentMethods: []
        };
        this.customers.set(customer.id, customer);
        return customer;
    }

    /**
     * Create a subscription
     */
    async createSubscription(
        customerId: string,
        priceId: string
    ): Promise<StripeSubscription> {
        if (this.isTestMode) {
            const subscriptionId = `sub_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
            const now = Date.now();
            const subscription: StripeSubscription = {
                id: subscriptionId,
                customerId,
                priceId,
                status: 'active',
                currentPeriodStart: now,
                currentPeriodEnd: now + 30 * 24 * 60 * 60 * 1000
            };
            this.subscriptions.set(subscriptionId, subscription);
            return subscription;
        }

        const stripe = getStripeClient(this.secretKey);
        const stripeSub = await stripe.subscriptions.create({
            customer: customerId,
            items: [{ price: priceId }]
        });

        const subscription: StripeSubscription = {
            id: stripeSub.id,
            customerId: stripeSub.customer as string,
            priceId,
            status: stripeSub.status as StripeSubscription['status'],
            currentPeriodStart: stripeSub.current_period_start * 1000,
            currentPeriodEnd: stripeSub.current_period_end * 1000
        };
        this.subscriptions.set(subscription.id, subscription);
        return subscription;
    }

    /**
     * Cancel a subscription
     */
    async cancelSubscription(subscriptionId: string): Promise<StripeSubscription> {
        if (this.isTestMode) {
            const subscription = this.subscriptions.get(subscriptionId);
            if (!subscription) {
                throw new Error('Subscription not found');
            }
            subscription.status = 'canceled';
            return subscription;
        }

        const stripe = getStripeClient(this.secretKey);
        const stripeSub = await stripe.subscriptions.cancel(subscriptionId);

        const subscription: StripeSubscription = {
            id: stripeSub.id,
            customerId: stripeSub.customer as string,
            priceId: stripeSub.items.data[0]?.price?.id ?? '',
            status: 'canceled',
            currentPeriodStart: stripeSub.current_period_start * 1000,
            currentPeriodEnd: stripeSub.current_period_end * 1000
        };
        this.subscriptions.set(subscription.id, subscription);
        return subscription;
    }

    /**
     * Report metered API usage to Stripe
     */
    async reportUsage(subscriptionItem: string, quantity: number, action: 'increment' | 'set' = 'increment'): Promise<void> {
        if (this.isTestMode) {
            console.log(`[StripePayment-Test] Metered usage reported: ${quantity} units for ${subscriptionItem}`);
            return;
        }

        const stripe = getStripeClient(this.secretKey);
        await stripe.subscriptionItems.createUsageRecord(
            subscriptionItem,
            {
                quantity,
                timestamp: Math.floor(Date.now() / 1000),
                action,
            }
        );
    }

    /**
     * Verify webhook signature using HMAC-SHA256 (Stripe v1 scheme)
     */
    verifyWebhookSignature(payload: string, signature: string): boolean {
        if (this.isTestMode) {
            return true;
        }

        if (!this.webhookSecret) {
            return false;
        }

        // Stripe signature header format: t=<timestamp>,v1=<signature>
        const elements = signature.split(',');
        const timestampStr = elements.find(e => e.startsWith('t='));
        const sigStr = elements.find(e => e.startsWith('v1='));

        if (!timestampStr || !sigStr) {
            return false;
        }

        const timestamp = timestampStr.slice(2);
        const expectedSig = sigStr.slice(3);

        // Compute expected signature
        const signedPayload = `${timestamp}.${payload}`;
        const computedSig = crypto
            .createHmac('sha256', this.webhookSecret)
            .update(signedPayload, 'utf8')
            .digest('hex');

        // Timing-safe comparison
        try {
            return crypto.timingSafeEqual(
                Buffer.from(expectedSig, 'hex'),
                Buffer.from(computedSig, 'hex')
            );
        } catch {
            return false;
        }
    }

    /**
     * Handle webhook event
     */
    async handleWebhook(event: { type: string; data: any }): Promise<void> {
        switch (event.type) {
            case 'payment_intent.succeeded': {
                const pi = this.paymentIntents.get(event.data.id);
                if (pi) pi.status = 'succeeded';
                console.log('[StripePayment] Payment succeeded:', event.data.id);
                break;
            }
            case 'payment_intent.payment_failed':
                console.log('[StripePayment] Payment failed:', event.data.id);
                break;
            case 'customer.subscription.created':
                console.log('[StripePayment] Subscription created:', event.data.id);
                break;
            case 'customer.subscription.updated': {
                const sub = this.subscriptions.get(event.data.id);
                if (sub && event.data.status) {
                    sub.status = event.data.status;
                }
                console.log('[StripePayment] Subscription updated:', event.data.id);
                break;
            }
            case 'customer.subscription.deleted': {
                const sub = this.subscriptions.get(event.data.id);
                if (sub) sub.status = 'canceled';
                console.log('[StripePayment] Subscription canceled:', event.data.id);
                break;
            }
            case 'invoice.paid':
                console.log('[StripePayment] Invoice paid:', event.data.id);
                break;
            case 'invoice.payment_failed':
                console.log('[StripePayment] Invoice payment failed:', event.data.id);
                break;
            default:
                console.log('[StripePayment] Unhandled event:', event.type);
        }
    }

    /**
     * Get payment processor metrics
     */
    getMetrics(): {
        totalCustomers: number;
        activeSubscriptions: number;
        totalPaymentIntents: number;
        successfulPayments: number;
        isTestMode: boolean;
    } {
        const successfulPayments = Array.from(this.paymentIntents.values())
            .filter(pi => pi.status === 'succeeded').length;
        const activeSubscriptions = Array.from(this.subscriptions.values())
            .filter(s => s.status === 'active').length;

        return {
            totalCustomers: this.customers.size,
            activeSubscriptions,
            totalPaymentIntents: this.paymentIntents.size,
            successfulPayments,
            isTestMode: this.isTestMode
        };
    }
}

/**
 * Create a test Stripe processor for development
 */
export function createTestStripeProcessor(): StripePaymentProcessor {
    return new StripePaymentProcessor({
        secretKey: 'sk_test_placeholder',
        webhookSecret: 'whsec_test_placeholder',
        currency: 'usd'
    });
}
