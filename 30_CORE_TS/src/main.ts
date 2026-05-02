/**
 * KAIRON - Main Entry Point
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { createProductionServer } from './server/ProductionServer';
import { V } from './types';

async function main() {
    const port = parseInt(process.env.PORT || '8080');
    const host = process.env.HOST || '0.0.0.0';
    const nodeId = process.env.NODE_ID || `kairon-node-${Math.random().toString(36).substring(7)}`;

    const server = await createProductionServer({
        port,
        host,
        nodeId,
        identity: {
            id: nodeId,
            publicKey: 'PROD_KEY_PLACEHOLDER',
            claims: new Map()
        } as any,
        enableHealthChecks: true,
        enableMetrics: true,
        scaleConfig: {
            zone: process.env.ZONE || 'global'
        }
    });

    // Graceful shutdown
    process.on('SIGTERM', async () => {
        console.log('SIGTERM received. Shutting down...');
        await server.stop();
        process.exit(0);
    });

    process.on('SIGINT', async () => {
        console.log('SIGINT received. Shutting down...');
        await server.stop();
        process.exit(0);
    });
}

main().catch(err => {
    console.error('FAILED TO START KAIRON:', err);
    process.exit(1);
});
