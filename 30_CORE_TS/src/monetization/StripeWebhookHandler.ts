/**
 * KAIRON - Stripe Webhook Handler
 * Handles incoming Stripe webhook events for payment lifecycle
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { StripePaymentProcessor } from './StripePaymentProcessor';
import { MarketplacePlatform } from './MarketplacePlatform';

export interface WebhookEvent {
    id: string;
    type: string;
    data: {
        object: Record<string, any>;
    };
    created: number;
}

/**
 * Stripe Webhook Handler
 * 
 * Processes Stripe webhook events for:
 * - Payment confirmations
 * - Subscription lifecycle
 * - Invoice processing
 * - Dispute handling
 */
export class StripeWebhookHandler {
    private processor: StripePaymentProcessor;
    private marketplace: MarketplacePlatform;
    private processedEvents: Set<string> = new Set();

    constructor(processor: StripePaymentProcessor, marketplace: MarketplacePlatform) {
        this.processor = processor;
        this.marketplace = marketplace;
    }

    /**
     * Handle incoming webhook request
     */
    async handleWebhook(
        payload: string,
        signature: string
    ): Promise<{ success: boolean; message: string }> {
        // Verify webhook signature
        if (!this.processor.verifyWebhookSignature(payload, signature)) {
            return { success: false, message: 'Invalid signature' };
        }

        // Parse event
        let event: WebhookEvent;
        try {
            event = JSON.parse(payload);
        } catch {
            return { success: false, message: 'Invalid JSON payload' };
        }

        // Idempotency check
        if (this.processedEvents.has(event.id)) {
            return { success: true, message: 'Event already processed' };
        }

        // Process event
        try {
            await this.processEvent(event);
            this.processedEvents.add(event.id);

            // Cleanup old events (keep last 10000)
            if (this.processedEvents.size > 10000) {
                const iterator = this.processedEvents.values();
                for (let i = 0; i < 1000; i++) {
                    const result = iterator.next();
                    if (result.done) break;
                    this.processedEvents.delete(result.value);
                }
            }

            return { success: true, message: `Processed ${event.type}` };
        } catch (error) {
            console.error('[Webhook] Error processing event:', error);
            return { success: false, message: `Error: ${error}` };
        }
    }

    /**
     * Process a webhook event
     */
    private async processEvent(event: WebhookEvent): Promise<void> {
        const data = event.data.object;

        switch (event.type) {
            // Payment Intent Events
            case 'payment_intent.succeeded':
                await this.handlePaymentSucceeded(data);
                break;
            case 'payment_intent.payment_failed':
                await this.handlePaymentFailed(data);
                break;

            // Subscription Events
            case 'customer.subscription.created':
                await this.handleSubscriptionCreated(data);
                break;
            case 'customer.subscription.updated':
                await this.handleSubscriptionUpdated(data);
                break;
            case 'customer.subscription.deleted':
                await this.handleSubscriptionDeleted(data);
                break;

            // Invoice Events
            case 'invoice.paid':
                await this.handleInvoicePaid(data);
                break;
            case 'invoice.payment_failed':
                await this.handleInvoicePaymentFailed(data);
                break;

            // Customer Events
            case 'customer.created':
                console.log('[Webhook] Customer created:', data.id);
                break;

            // Refund Events
            case 'charge.refunded':
                await this.handleRefund(data);
                break;

            default:
                console.log('[Webhook] Unhandled event type:', event.type);
        }
    }

    private async handlePaymentSucceeded(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Payment succeeded:', data.id);
        // Update transaction status in marketplace
        // In production, would look up transaction by stripePaymentIntentId
    }

    private async handlePaymentFailed(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Payment failed:', data.id, 'Reason:', data.last_payment_error?.message);
        // Mark transaction as failed, notify user
    }

    private async handleSubscriptionCreated(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Subscription created:', data.id);
        // Provision subscription access
    }

    private async handleSubscriptionUpdated(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Subscription updated:', data.id, 'Status:', data.status);
        // Update subscription status in marketplace
    }

    private async handleSubscriptionDeleted(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Subscription canceled:', data.id);
        // Revoke subscription access
    }

    private async handleInvoicePaid(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Invoice paid:', data.id, 'Amount:', data.amount_paid);
        // Record payment, extend subscription
    }

    private async handleInvoicePaymentFailed(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Invoice payment failed:', data.id);
        // Notify user, schedule retry
    }

    private async handleRefund(data: Record<string, any>): Promise<void> {
        console.log('[Webhook] Refund processed:', data.id, 'Amount:', data.amount_refunded);
        // Update transaction status, adjust revenue share
    }
}
