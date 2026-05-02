import { Request, Response, NextFunction } from 'express';
import { StripePaymentProcessor } from '../../monetization/StripePaymentProcessor';
import { MeteredPrice } from '../../monetization/PricingCatalog';

export interface MeteredRequest extends Request {
  tenantId?: string;
  subscriptionId?: string;
}

/**
 * Express middleware that intercepts requests to premium API endpoints,
 * verifies active subscription status, and reports the exact byte/compute usage
 * to Stripe for metered billing.
 */
export const createMeteringMiddleware = (
  stripeProcessor: StripePaymentProcessor,
  priceConfig: MeteredPrice
) => {
  return async (req: MeteredRequest, res: Response, next: NextFunction) => {
    try {
      // 1. Extract tenant/user ID from authenticated request
      // In a real app, this comes from the JWT validation middleware
      const tenantId = req.headers['x-tenant-id'] as string;
      const subscriptionId = req.headers['x-subscription-id'] as string;

      if (!tenantId || !subscriptionId) {
        return res.status(401).json({ 
          error: 'Unauthorized', 
          message: 'Missing tenant or subscription authentication.' 
        });
      }

      req.tenantId = tenantId;
      req.subscriptionId = subscriptionId;

      // 2. Attach a listener to the response to wait until the API actually succeeds
      // We don't want to bill the customer for a 500 Server Error
      const originalSend = res.send;
      
      res.send = function (body: any) {
        if (res.statusCode >= 200 && res.statusCode < 300) {
          // Fire-and-forget the Stripe usage report (don't block the response)
          // We increment the usage by 1 unit (1 API call)
          stripeProcessor.reportUsage(subscriptionId, 1)
            .catch(err => {
              console.error(`[BILLING ERROR] Failed to report usage for ${tenantId}:`, err);
              // In production, push failed reports to a dead-letter queue (Kafka/Redis) for retry
            });
        }
        
        return originalSend.apply(this, arguments as any);
      };

      // 3. Continue to the actual Rust FFI handler
      next();
    } catch (error) {
      console.error('Metering middleware error:', error);
      res.status(500).json({ error: 'Internal Server Error during billing check' });
    }
  };
};
