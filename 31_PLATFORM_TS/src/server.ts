/**
 * KAIRON Platform - Server Entry Point
 * Standalone server for KAIRON Platform
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { createExpressAppWithWebSocket } from './index';
import * as dotenv from 'dotenv';

dotenv.config();

async function main() {
    const port = process.env.PORT || 3000;
    const config = {
        jwtSecret: process.env.JWT_SECRET || 'dev-secret-key-change-in-production',
        jwtExpiresIn: process.env.JWT_EXPIRES_IN || '24h',
        storage: {
            s3Bucket: process.env.S3_BUCKET,
            s3Region: process.env.S3_REGION || 'us-east-1',
            awsAccessKeyId: process.env.AWS_ACCESS_KEY_ID,
            awsSecretAccessKey: process.env.AWS_SECRET_ACCESS_KEY,
            localPath: process.env.LOCAL_STORAGE_PATH,
        },
        rateLimit: {
            requestsPerMinute: parseInt(process.env.RATE_LIMIT_PER_MINUTE || '100'),
            requestsPerHour: parseInt(process.env.RATE_LIMIT_PER_HOUR || '1000'),
            requestsPerDay: parseInt(process.env.RATE_LIMIT_PER_DAY || '10000'),
        },
        logLevel: process.env.LOG_LEVEL || 'info',
    };

    console.log('🚀 Starting KAIRON Platform...');
    console.log(`📝 Configuration:`, {
        port,
        jwtExpiresIn: config.jwtExpiresIn,
        storage: config.storage.s3Bucket ? 'S3' : 'Local',
        rateLimit: config.rateLimit,
    });

    const { server, wsServer } = await createExpressAppWithWebSocket(config);

    server.listen(port, () => {
        console.log(`✅ KAIRON Platform running on http://localhost:${port}`);
        console.log(`📊 Health: http://localhost:${port}/health`);
        console.log(`📈 Metrics: http://localhost:${port}/metrics`);
        console.log(`🔌 WebSocket: ws://localhost:${port}/api/sync/stream`);
    });
}

main().catch((error) => {
    console.error('❌ Failed to start platform:', error);
    process.exit(1);
});


