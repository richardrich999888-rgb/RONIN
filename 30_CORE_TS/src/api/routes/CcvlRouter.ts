import { Router, Request, Response } from 'express';
import { StripePaymentProcessor } from '../../monetization/StripePaymentProcessor';
import { MeteredRequest, createMeteringMiddleware } from '../middleware/BillingMeterMiddleware';
import { KAIRON_PRICING } from '../../monetization/PricingCatalog';
import {
  CcvlEngine,
  EngineNotConfiguredError,
  EngineRequestError,
  createCcvlEngineFromEnv
} from '../engines/EngineGateway';

export function createCcvlRouter(
  stripeProcessor: StripePaymentProcessor,
  ccvlEngine: CcvlEngine | null = createCcvlEngineFromEnv()
): Router {
  const router = Router();
  
  // Attach metering middleware configured for the CCVL Resolution price
  const meterMiddleware = createMeteringMiddleware(
    stripeProcessor, 
    KAIRON_PRICING.Metered.CCVL_RESOLUTION
  );

  router.post('/resolve', meterMiddleware, async (req: Request, res: Response) => {
    try {
      const { signals, contentHash } = req.body;
      const meteredReq = req as MeteredRequest;

      if (!signals || !Array.isArray(signals) || !contentHash) {
        return res.status(400).json({ 
          error: 'Bad Request', 
          message: 'Missing required fields: signals (array), contentHash' 
        });
      }

      if (!ccvlEngine) {
        throw new EngineNotConfiguredError(
          'CCVL engine is not configured. Set KAIRON_CCVL_ENGINE_URL or KAIRON_CCVL_RESOLVE_URL.'
        );
      }

      const result = await ccvlEngine.resolve({
        signals,
        contentHash,
        tenantId: meteredReq.tenantId,
        subscriptionId: meteredReq.subscriptionId
      });

      return res.status(200).json(result);
    } catch (error) {
      return handleCcvlError(res, error);
    }
  });

  return router;
}

function handleCcvlError(res: Response, error: unknown): Response {
  if (error instanceof EngineNotConfiguredError) {
    return res.status(503).json({
      error: 'CCVL_ENGINE_UNAVAILABLE',
      code: error.code,
      message: error.message
    });
  }

  if (error instanceof EngineRequestError) {
    return res.status(502).json({
      error: 'CCVL_ENGINE_REQUEST_FAILED',
      code: error.code,
      message: error.message,
      upstreamStatus: error.status
    });
  }

  console.error('CCVL Engine Error:', error);
  return res.status(500).json({ error: 'Internal CCVL Processing Error' });
}
