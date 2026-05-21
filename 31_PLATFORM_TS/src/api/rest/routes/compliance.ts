/**
 * KAIRON Platform - Compliance & Tax Routes
 * REST API endpoints for tax optimization and compliance
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { APIRequest, APIResponse } from '../../../types';
import { KaironPlatform } from '../../../service/platform';

export function createComplianceRoutes(platform: KaironPlatform) {
    const taxOptimizer = platform.getTaxOptimizer();

    return {
        /**
         * POST /api/compliance/optimize-region - Optimize region for tax/compliance
         */
        async optimizeRegion(req: APIRequest): Promise<APIResponse> {
            try {
                const { tenantId, dataSize, dataType } = req.body as {
                    tenantId: string;
                    dataSize: number;
                    dataType?: string;
                };

                if (!tenantId || !dataSize) {
                    return {
                        status: 400,
                        body: { error: 'Missing tenantId or dataSize', code: 'INVALID_REQUEST' },
                    };
                }

                const optimization = await taxOptimizer.optimizeDataPlacement(tenantId, dataSize);

                return {
                    status: 200,
                    body: optimization,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to optimize region', code: 'OPTIMIZE_REGION_ERROR' },
                };
            }
        },

        /**
         * GET /api/compliance/status/:tenantId - Get compliance status
         */
        async getComplianceStatus(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.query?.tenantId || req.path.split('/').pop() || '';
                
                const tenantManager = platform.getTenantManager();
                const tenant = tenantManager.getTenant(tenantId);

                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                const status = taxOptimizer.getComplianceStatus(tenant);

                return {
                    status: 200,
                    body: status,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get compliance status', code: 'GET_COMPLIANCE_ERROR' },
                };
            }
        },
    };
}




















