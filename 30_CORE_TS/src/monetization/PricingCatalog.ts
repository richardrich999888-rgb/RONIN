import { Stripe } from 'stripe';

export enum KaironProductId {
  CCVL_TRUTH_ENGINE = 'prod_ccvl_truth_engine',
  PRISM_PROVENANCE = 'prod_prism_provenance',
  AI_QBFT_VALIDATOR = 'prod_aiqbft_validator',
}

export interface MeteredPrice {
  priceId: string;
  name: string;
  unitAmount: number; // in cents
  currency: string;
}

export interface SubscriptionPrice {
  priceId: string;
  name: string;
  interval: 'month' | 'year';
  unitAmount: number; // in cents
  currency: string;
}

/**
 * Hardcoded Pricing Catalog mapped to Stripe Dashboard objects.
 * In a real environment, these string IDs map to actual created Stripe Prices.
 */
export const KAIRON_PRICING = {
  // Metered Micro-transactions
  Metered: {
    CCVL_RESOLUTION: {
      priceId: 'price_ccvl_resolution_metered', // Placeholder for actual Stripe metered price ID
      name: 'CCVL Truth Engine Resolution',
      unitAmount: 15, // $0.15 per API call
      currency: 'usd',
    } as MeteredPrice,

    PRISM_SIGNATURE: {
      priceId: 'price_prism_signature_metered',
      name: 'PRISM Content Attestation Signature',
      unitAmount: 5, // $0.05 per API call
      currency: 'usd',
    } as MeteredPrice,

    QBFT_BLOCK_FINALIZED: {
      priceId: 'price_qbft_block_metered',
      name: 'AI-QBFT Block Finalization (Variable)',
      unitAmount: 0.1, // $0.001 (fractional cent handled by Stripe tiering)
      currency: 'usd',
    } as MeteredPrice,
  },

  // Fixed Recurring Subscriptions
  Subscriptions: {
    QBFT_VALIDATOR_NODE: {
      priceId: 'price_qbft_validator_monthly',
      name: 'AI-QBFT Dedicated Validator Node',
      interval: 'month',
      unitAmount: 50000, // $500.00 / month
      currency: 'usd',
    } as SubscriptionPrice,
  },
};
