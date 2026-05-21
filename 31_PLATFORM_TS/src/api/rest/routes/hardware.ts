/**
 * KAIRON Platform - Hardware Acceleration Routes
 * REST API endpoints for GPU, CPU, IO optimization
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { APIRequest, APIResponse } from '../../../types';
import { KaironPlatform } from '../../../service/platform';
import { HardwareManager } from '@kairon/core';

export function createHardwareRoutes(platform: KaironPlatform) {
    const hardwareManager = new HardwareManager({
        gpu: { enabled: true, useTensorRT: true, useRAPIDS: true },
        cpu: { useSIMD: true, useWorkerThreads: true },
        io: { compressionEnabled: true, asyncIO: true },
    });

    // Initialize hardware
    hardwareManager.initialize().catch(console.error);

    return {
        /**
         * GET /api/hardware/capabilities - Get hardware capabilities
         */
        async getCapabilities(req: APIRequest): Promise<APIResponse> {
            try {
                const capabilities = hardwareManager.getCapabilities();
                
                return {
                    status: 200,
                    body: capabilities,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get capabilities', code: 'GET_CAPABILITIES_ERROR' },
                };
            }
        },

        /**
         * GET /api/hardware/metrics - Get hardware performance metrics
         */
        async getMetrics(req: APIRequest): Promise<APIResponse> {
            try {
                const metrics = await hardwareManager.getPerformanceMetrics();
                
                return {
                    status: 200,
                    body: metrics,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get metrics', code: 'GET_METRICS_ERROR' },
                };
            }
        },

        /**
         * POST /api/hardware/optimize - Optimize operations using hardware
         */
        async optimizeOperations(req: APIRequest): Promise<APIResponse> {
            try {
                const { operations, state, clock } = req.body as {
                    operations: any[];
                    state: any;
                    clock: any;
                };

                if (!operations || !Array.isArray(operations)) {
                    return {
                        status: 400,
                        body: { error: 'Invalid operations', code: 'INVALID_OPERATIONS' },
                    };
                }

                const optimizedState = await hardwareManager.processOperations(
                    operations,
                    state || {},
                    clock || { logical: 0, node: '' }
                );

                return {
                    status: 200,
                    body: { state: optimizedState },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to optimize', code: 'OPTIMIZE_ERROR' },
                };
            }
        },
    };
}




















