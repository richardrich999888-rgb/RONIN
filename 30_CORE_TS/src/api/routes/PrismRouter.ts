import { Router, Request, Response } from 'express';
import { StripePaymentProcessor } from '../../monetization/StripePaymentProcessor';
import { MeteredRequest, createMeteringMiddleware } from '../middleware/BillingMeterMiddleware';
import { createFrictionMiddleware } from '../middleware/FrictionInterceptor';
import { KAIRON_PRICING } from '../../monetization/PricingCatalog';
import {
  EngineNotConfiguredError,
  EngineRequestError,
  PrismEngine,
  createPrismEngineFromEnv
} from '../engines/EngineGateway';

export function createPrismRouter(
  stripeProcessor: StripePaymentProcessor,
  prismEngine: PrismEngine | null = createPrismEngineFromEnv()
): Router {
  const router = Router();
  
  const meterMiddleware = createMeteringMiddleware(
    stripeProcessor, 
    KAIRON_PRICING.Metered.PRISM_SIGNATURE
  );
  
  const frictionMiddleware = createFrictionMiddleware();

  router.post('/attest', meterMiddleware, frictionMiddleware, async (req: Request, res: Response) => {
    try {
      const { entityId, contentPayload } = req.body;
      const meteredReq = req as MeteredRequest;

      if (!entityId || !contentPayload) {
        return res.status(400).json({ 
          error: 'Bad Request', 
          message: 'Missing required fields: entityId, contentPayload' 
        });
      }

      if (!prismEngine) {
        throw new EngineNotConfiguredError(
          'PRISM engine is not configured. Set KAIRON_PRISM_ENGINE_URL or KAIRON_PRISM_ATTEST_URL.'
        );
      }

      const result = await prismEngine.attest({
        entityId,
        contentPayload,
        tenantId: meteredReq.tenantId,
        subscriptionId: meteredReq.subscriptionId
      });

      return res.status(200).json(result);
    } catch (error) {
      return handlePrismError(res, error);
    }
  });

  return router;
}

function handlePrismError(res: Response, error: unknown): Response {
  if (error instanceof EngineNotConfiguredError) {
    return res.status(503).json({
      error: 'PRISM_ENGINE_UNAVAILABLE',
      code: error.code,
      message: error.message
    });
  }

  if (error instanceof EngineRequestError) {
    return res.status(502).json({
      error: 'PRISM_ENGINE_REQUEST_FAILED',
      code: error.code,
      message: error.message,
      upstreamStatus: error.status
    });
  }

  console.error('PRISM Engine Error:', error);
  return res.status(500).json({ error: 'Internal PRISM Content Attestation Error' });
}
