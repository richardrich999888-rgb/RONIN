/**
 * KAIRON Platform - Main Entry Point
 * Multi-tenant managed service for KAIRON
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export * from './types';
export * from './runtime/tenant';
export * from './auth/auth_service';
export * from './storage/storage_service';
export * from './gateway/gateway';
export * from './gateway/rate_limiter';
export * from './monitoring/metrics';
export * from './monitoring/logging';
export * from './monitoring/health';
export * from './service/platform';

import { KaironPlatform, PlatformConfig } from './service/platform';
import express from 'express';
import { createServer } from 'http';
import { KaironWebSocketServer } from './api/websocket/server';
import { initializeTracing } from './monitoring/tracing';

import { createCcvlRouter } from '../core/src/api/routes/CcvlRouter';
import { createPrismRouter } from '../core/src/api/routes/PrismRouter';
import { createQbftRouter } from '../core/src/api/routes/QbftRouter';
import { createTestStripeProcessor } from '../core/src/monetization/StripePaymentProcessor';

/**
 * Global Stripe Processor instance for premium API metered billing
 */
const stripeProcessor = createTestStripeProcessor();

/**
 * Create and start Kairon Platform server
 */
export async function createPlatform(config: PlatformConfig): Promise<KaironPlatform> {
    const platform = new KaironPlatform(config);
    await platform.initialize();
    return platform;
}

/**
 * Create Express app with Kairon Platform
 */
export async function createExpressApp(config: PlatformConfig): Promise<express.Application> {
    const platform = await createPlatform(config);
    const app = express();

    // Middleware
    app.use(express.json());
    app.use(express.urlencoded({ extended: true }));

    // Health check
    app.get('/health', async (req, res) => {
        const health = await platform.getHealth();
        res.status(health.status === 'healthy' ? 200 : 503).json(health);
    });

    // Metrics (Prometheus format)
    app.get('/metrics', async (req, res) => {
        const metrics = await platform.getMetrics();
        res.setHeader('Content-Type', 'text/plain');
        res.send(metrics);
    });

    // API routes
    const gateway = platform.getGateway();

    // ─── PREMIUM METERED API ROUTES ──────────────────────────────────
    app.use('/api/v1/premium/ccvl', createCcvlRouter(stripeProcessor));
    app.use('/api/v1/premium/prism', createPrismRouter(stripeProcessor));
    app.use('/api/v1/premium/qbft', createQbftRouter(stripeProcessor));

    // Stripe Webhooks (Must be raw body for signature verification in prod)
    app.post('/api/webhooks/stripe', express.raw({type: 'application/json'}), async (req, res) => {
        try {
            await stripeProcessor.handleWebhook({ type: 'webhook.received', data: req.body });
            res.json({ received: true });
        } catch (err) {
            res.status(400).send(`Webhook Error`);
        }
    });

    // Use gateway for standard platform API routes
    app.use('/api', (req, res) => {
        gateway.handleRequest(req as any, res);
    });

    return app;
}

/**
 * Create Express app with WebSocket server
 */
export async function createExpressAppWithWebSocket(config: PlatformConfig): Promise<{
    app: express.Application;
    server: any;
    wsServer: KaironWebSocketServer;
}> {
    // Initialize tracing if enabled
    if (process.env.OTEL_ENABLED !== 'false') {
        initializeTracing({
            serviceName: 'kairon-platform',
            serviceVersion: process.env.npm_package_version || '1.0.0',
            otlpEndpoint: process.env.OTEL_EXPORTER_OTLP_ENDPOINT,
            enabled: true,
        });
    }

    const platform = await createPlatform(config);
    const app = express();
    const server = createServer(app);

    // Middleware
    app.use(express.json());
    app.use(express.urlencoded({ extended: true }));

    // Health check
    app.get('/health', async (req, res) => {
        const health = await platform.getHealth();
        res.status(health.status === 'healthy' ? 200 : 503).json(health);
    });

    // Metrics (Prometheus format)
    app.get('/metrics', async (req, res) => {
        const metrics = await platform.getMetrics();
        res.setHeader('Content-Type', 'text/plain');
        res.send(metrics);
    });

    // API routes
    const gateway = platform.getGateway();

    // ─── PREMIUM METERED API ROUTES ──────────────────────────────────
    app.use('/api/v1/premium/ccvl', createCcvlRouter(stripeProcessor));
    app.use('/api/v1/premium/prism', createPrismRouter(stripeProcessor));
    app.use('/api/v1/premium/qbft', createQbftRouter(stripeProcessor));

    // Stripe Webhooks (Must be raw body for signature verification in prod)
    app.post('/api/webhooks/stripe', express.raw({type: 'application/json'}), async (req, res) => {
        try {
            await stripeProcessor.handleWebhook({ type: 'webhook.received', data: req.body });
            res.json({ received: true });
        } catch (err) {
            res.status(400).send(`Webhook Error`);
        }
    });

    // Use gateway for standard platform API routes
    app.use('/api', (req, res) => {
        gateway.handleRequest(req as any, res);
    });

    // WebSocket server
    const wsServer = new KaironWebSocketServer(server, {
        platform,
        path: '/api/sync/stream',
        heartbeatInterval: 30000,
    });

    return { app, server, wsServer };
}


