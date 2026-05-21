what/**
 * KAIRON Platform - Sync Routes
 * REST API endpoints for synchronization operations
 */

import { APIRequest, APIResponse, SyncOperation, SyncResult } from '../../../types';
import { KaironPlatform } from '../../../service/platform';

export function createSyncRoutes(platform: KaironPlatform) {
    return {
        /**
         * POST /api/sync - Sync operations
         */
        async sync(req: APIRequest): Promise<APIResponse> {
            try {
                const { namespace, operations } = req.body as {
                    namespace: string;
                    operations: SyncOperation[];
                };

                if (!namespace || typeof namespace !== 'string') {
                    return {
                        status: 400,
                        body: { error: 'Invalid namespace', code: 'INVALID_NAMESPACE' },
                    };
                }

                if (!Array.isArray(operations)) {
                    return {
                        status: 400,
                        body: { error: 'Invalid operations', code: 'INVALID_OPERATIONS' },
                    };
                }

                const tenantId = req.tenantId;

                // Verify tenant exists
                const tenantManager = platform.getTenantManager();
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Sync operations
                const result = await platform.sync(tenantId, namespace, operations);

                return {
                    status: 200,
                    body: result,
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to sync', code: 'SYNC_ERROR' },
                };
            }
        },

        /**
         * POST /api/sync/batch - Batch sync operations
         */
        async batchSync(req: APIRequest): Promise<APIResponse> {
            try {
                const { operations } = req.body as {
                    operations: Array<{ namespace: string; operations: SyncOperation[] }>;
                };

                if (!Array.isArray(operations)) {
                    return {
                        status: 400,
                        body: { error: 'Invalid batch operations', code: 'INVALID_BATCH' },
                    };
                }

                const tenantId = req.tenantId;
                const results: Array<{ namespace: string; result: SyncResult }> = [];

                // Verify tenant exists
                const tenantManager = platform.getTenantManager();
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Process each namespace
                for (const { namespace, operations: ops } of operations) {
                    try {
                        const result = await platform.sync(tenantId, namespace, ops);
                        results.push({ namespace, result });
                    } catch (error: any) {
                        results.push({
                            namespace,
                            result: {
                                applied: 0,
                                clock: { logical: 0, node: '' },
                                conflicts: [],
                            },
                        });
                    }
                }

                return {
                    status: 200,
                    body: { results },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to batch sync', code: 'BATCH_SYNC_ERROR' },
                };
            }
        },

        /**
         * GET /api/sync/status - Get sync status
         */
        async getSyncStatus(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.tenantId;
                const namespace = req.query?.namespace as string;

                // Verify tenant exists
                const tenantManager = platform.getTenantManager();
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Get usage statistics
                const usage = tenantManager.getUsage(tenantId);

                return {
                    status: 200,
                    body: {
                        tenantId,
                        namespace: namespace || 'all',
                        status: 'active',
                        operations: usage.operations,
                        storage: usage.storage,
                        connections: usage.connections,
                        collections: usage.collections,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get sync status', code: 'GET_STATUS_ERROR' },
                };
            }
        },
    };
}




















