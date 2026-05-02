import { Router, Request, Response } from 'express';
import { StripePaymentProcessor } from '../../monetization/StripePaymentProcessor';
import { MeteredRequest, createMeteringMiddleware } from '../middleware/BillingMeterMiddleware';
import { KAIRON_PRICING } from '../../monetization/PricingCatalog';
import {
  EngineNotConfiguredError,
  EngineRequestError,
  QbftEngine,
  createQbftEngineFromEnv
} from '../engines/EngineGateway';

export function createQbftRouter(
  stripeProcessor: StripePaymentProcessor,
  qbftEngine: QbftEngine | null = createQbftEngineFromEnv()
): Router {
  const router = Router();
  
  // Metering for individual block finalization proxying (variable microtransaction)
  const meterMiddleware = createMeteringMiddleware(
    stripeProcessor, 
    KAIRON_PRICING.Metered.QBFT_BLOCK_FINALIZED
  );

  // 1. Recurring Subscription Endpoint (Fixed Cost)
  router.post('/provision-node', async (req: Request, res: Response) => {
    try {
      const { customerId } = req.body;
      if (!customerId) return res.status(400).json({ error: 'Requires customerId' });

      if (!qbftEngine) {
        throw new EngineNotConfiguredError(
          'QBFT engine is not configured. Set KAIRON_QBFT_ENGINE_URL or dedicated KAIRON_QBFT_*_URL values.'
        );
      }

      const provisionResult = await qbftEngine.provisionNode({ customerId });
      
      // We explicitly charge a fixed monthly subscription via Stripe
      const subscriptionInfo = await stripeProcessor.createSubscription(
        customerId, 
        KAIRON_PRICING.Subscriptions.QBFT_VALIDATOR_NODE.priceId
      );

      return res.status(201).json({
        ...provisionResult,
        subscription: subscriptionInfo
      });
    } catch (error) {
      return handleQbftError(res, error, 'Internal Node Provisioning Error');
    }
  });

  // 2. Metered API Endpoint (Usage-based)
  router.post('/propose-block', meterMiddleware, async (req: Request, res: Response) => {
    try {
      const { data_payload } = req.body;
      const meteredReq = req as MeteredRequest;
      if (!data_payload) {
        return res.status(400).json({ error: 'Requires block data_payload' });
      }

      if (!qbftEngine) {
        throw new EngineNotConfiguredError(
          'QBFT engine is not configured. Set KAIRON_QBFT_ENGINE_URL or dedicated KAIRON_QBFT_*_URL values.'
        );
      }

      const blockResult = await qbftEngine.proposeBlock({
        dataPayload: data_payload,
        tenantId: meteredReq.tenantId,
        subscriptionId: meteredReq.subscriptionId
      });

      return res.status(200).json(blockResult);
    } catch (error) {
      return handleQbftError(res, error, 'Internal Consensus Error');
    }
  });

  return router;
}

function handleQbftError(res: Response, error: unknown, fallbackMessage: string): Response {
  if (error instanceof EngineNotConfiguredError) {
    return res.status(503).json({
      error: 'QBFT_ENGINE_UNAVAILABLE',
      code: error.code,
      message: error.message
    });
  }

  if (error instanceof EngineRequestError) {
    return res.status(502).json({
      error: 'QBFT_ENGINE_REQUEST_FAILED',
      code: error.code,
      message: error.message,
      upstreamStatus: error.status
    });
  }

  console.error('QBFT Route Error:', error);
  return res.status(500).json({ error: fallbackMessage });
}
