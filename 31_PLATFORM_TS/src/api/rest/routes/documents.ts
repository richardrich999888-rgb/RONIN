/**
 * KAIRON Platform - Document Management Routes
 * REST API endpoints for document operations
 */

import { APIRequest, APIResponse, SyncOperation } from '../../../types';
import { KaironPlatform } from '../../../service/platform';
import { HLC } from '@kairon/core';

export function createDocumentRoutes(platform: KaironPlatform) {
    const tenantManager = platform.getTenantManager();

    return {
        /**
         * GET /api/collections/:id/documents - Query documents
         */
        async queryDocuments(req: APIRequest): Promise<APIResponse> {
            try {
                const collectionId = req.query?.id || req.path.split('/')[3] || '';
                const tenantId = req.tenantId;

                // Get query parameters
                const limit = parseInt(req.query?.limit || '100');
                const offset = parseInt(req.query?.offset || '0');
                const prefix = req.query?.prefix || '';

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Get state store for collection
                const nodeId = `platform_${Date.now()}`;
                const store = tenantManager.getStateStore(tenantId, collectionId, nodeId);
                const state = store.getState();

                // Filter by prefix if provided
                let documents = Object.entries(state);
                if (prefix) {
                    documents = documents.filter(([key]) => key.startsWith(prefix));
                }

                // Apply pagination
                const paginated = documents.slice(offset, offset + limit);

                return {
                    status: 200,
                    body: {
                        documents: paginated.map(([key, value]) => ({
                            id: key,
                            key,
                            value,
                        })),
                        total: documents.length,
                        limit,
                        offset,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to query documents', code: 'QUERY_DOCUMENTS_ERROR' },
                };
            }
        },

        /**
         * POST /api/collections/:id/documents - Create document
         */
        async createDocument(req: APIRequest): Promise<APIResponse> {
            try {
                const collectionId = req.query?.id || req.path.split('/')[3] || '';
                const tenantId = req.tenantId;
                const { key, value } = req.body as { key: string; value: any };

                if (!key || typeof key !== 'string') {
                    return {
                        status: 400,
                        body: { error: 'Invalid document key', code: 'INVALID_KEY' },
                    };
                }

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Create sync operation
                const nodeId = `platform_${Date.now()}`;
                const clock = new HLC(nodeId);
                const operation: SyncOperation = {
                    id: `op_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
                    type: 'set',
                    key,
                    payload: value,
                    clock: clock.now(),
                    identity: nodeId,
                    deps: [],
                };

                // Apply operation via sync
                const result = await platform.sync(tenantId, collectionId, [operation]);

                return {
                    status: 201,
                    body: {
                        id: key,
                        key,
                        value,
                        clock: operation.clock,
                        applied: result.applied > 0,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to create document', code: 'CREATE_DOCUMENT_ERROR' },
                };
            }
        },

        /**
         * GET /api/collections/:id/documents/:docId - Get document
         */
        async getDocument(req: APIRequest): Promise<APIResponse> {
            try {
                const collectionId = req.query?.id || req.path.split('/')[3] || '';
                const docId = req.query?.docId || req.path.split('/')[5] || '';
                const tenantId = req.tenantId;

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Get state store for collection
                const nodeId = `platform_${Date.now()}`;
                const store = tenantManager.getStateStore(tenantId, collectionId, nodeId);
                const state = store.getState();

                const value = state[docId];
                if (value === undefined) {
                    return {
                        status: 404,
                        body: { error: 'Document not found', code: 'DOCUMENT_NOT_FOUND' },
                    };
                }

                return {
                    status: 200,
                    body: {
                        id: docId,
                        key: docId,
                        value,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get document', code: 'GET_DOCUMENT_ERROR' },
                };
            }
        },

        /**
         * PUT /api/collections/:id/documents/:docId - Update document
         */
        async updateDocument(req: APIRequest): Promise<APIResponse> {
            try {
                const collectionId = req.query?.id || req.path.split('/')[3] || '';
                const docId = req.query?.docId || req.path.split('/')[5] || '';
                const tenantId = req.tenantId;
                const { value } = req.body as { value: any };

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Create sync operation
                const nodeId = `platform_${Date.now()}`;
                const clock = new HLC(nodeId);
                const operation: SyncOperation = {
                    id: `op_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
                    type: 'set',
                    key: docId,
                    payload: value,
                    clock: clock.now(),
                    identity: nodeId,
                    deps: [],
                };

                // Apply operation via sync
                const result = await platform.sync(tenantId, collectionId, [operation]);

                return {
                    status: 200,
                    body: {
                        id: docId,
                        key: docId,
                        value,
                        clock: operation.clock,
                        applied: result.applied > 0,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to update document', code: 'UPDATE_DOCUMENT_ERROR' },
                };
            }
        },

        /**
         * DELETE /api/collections/:id/documents/:docId - Delete document
         */
        async deleteDocument(req: APIRequest): Promise<APIResponse> {
            try {
                const collectionId = req.query?.id || req.path.split('/')[3] || '';
                const docId = req.query?.docId || req.path.split('/')[5] || '';
                const tenantId = req.tenantId;

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Create delete operation
                const nodeId = `platform_${Date.now()}`;
                const clock = new HLC(nodeId);
                const operation: SyncOperation = {
                    id: `op_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
                    type: 'delete',
                    key: docId,
                    payload: null,
                    clock: clock.now(),
                    identity: nodeId,
                    deps: [],
                };

                // Apply operation via sync
                const result = await platform.sync(tenantId, collectionId, [operation]);

                return {
                    status: 200,
                    body: {
                        message: 'Document deleted',
                        id: docId,
                        applied: result.applied > 0,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to delete document', code: 'DELETE_DOCUMENT_ERROR' },
                };
            }
        },
    };
}

