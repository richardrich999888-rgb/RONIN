/**
 * KAIRON Platform - Tenant Management Routes
 * REST API endpoints for tenant operations
 */

import { APIRequest, APIResponse, TenantConfig } from '../../../types';
import { KaironPlatform } from '../../../service/platform';

export function createTenantRoutes(platform: KaironPlatform) {
    const tenantManager = platform.getTenantManager();

    return {
        /**
         * POST /api/tenants - Create tenant
         */
        async createTenant(req: APIRequest): Promise<APIResponse> {
            try {
                const body = req.body as TenantConfig;
                
                if (!body.name || typeof body.name !== 'string') {
                    return {
                        status: 400,
                        body: { error: 'Invalid tenant name', code: 'INVALID_NAME' },
                    };
                }

                const tenant = await platform.createTenant(body);
                
                return {
                    status: 201,
                    body: tenant,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to create tenant', code: 'CREATE_TENANT_ERROR' },
                };
            }
        },

        /**
         * GET /api/tenants/:id - Get tenant
         */
        async getTenant(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.query?.id || req.path.split('/').pop() || '';
                const tenant = tenantManager.getTenant(tenantId);

                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                return {
                    status: 200,
                    body: tenant,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get tenant', code: 'GET_TENANT_ERROR' },
                };
            }
        },

        /**
         * PUT /api/tenants/:id - Update tenant
         */
        async updateTenant(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.query?.id || req.path.split('/').pop() || '';
                const updates = req.body;

                const tenant = await tenantManager.updateTenant(tenantId, updates);

                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                return {
                    status: 200,
                    body: tenant,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to update tenant', code: 'UPDATE_TENANT_ERROR' },
                };
            }
        },

        /**
         * DELETE /api/tenants/:id - Delete tenant
         */
        async deleteTenant(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.query?.id || req.path.split('/').pop() || '';
                const deleted = await tenantManager.deleteTenant(tenantId);

                if (!deleted) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                return {
                    status: 200,
                    body: { message: 'Tenant deleted', id: tenantId },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to delete tenant', code: 'DELETE_TENANT_ERROR' },
                };
            }
        },

        /**
         * GET /api/tenants - List tenants
         */
        async listTenants(req: APIRequest): Promise<APIResponse> {
            try {
                const tenants = tenantManager.listTenants();
                
                return {
                    status: 200,
                    body: { tenants, count: tenants.length },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to list tenants', code: 'LIST_TENANTS_ERROR' },
                };
            }
        },

        /**
         * GET /api/tenants/:id/usage - Get tenant usage statistics
         */
        async getTenantUsage(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.query?.id || req.path.split('/')[3] || '';
                const usage = tenantManager.getUsage(tenantId);

                return {
                    status: 200,
                    body: usage,
                };
            } catch (error: any) {
                return {
                    status: 404,
                    body: { error: error.message || 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                };
            }
        },
    };
}

