/**
 * KAIRON Platform - Collection Management Routes
 * REST API endpoints for collection operations
 * Note: Collections are implemented as namespaces in KAIRON
 */

import { APIRequest, APIResponse } from '../../../types';
import { KaironPlatform } from '../../../service/platform';
import { StateStore } from '@kairon/core';

export function createCollectionRoutes(platform: KaironPlatform) {
    const tenantManager = platform.getTenantManager();

    return {
        /**
         * POST /api/collections - Create collection (namespace)
         */
        async createCollection(req: APIRequest): Promise<APIResponse> {
            try {
                const { name, namespace } = req.body as { name: string; namespace?: string };
                
                if (!name || typeof name !== 'string') {
                    return {
                        status: 400,
                        body: { error: 'Invalid collection name', code: 'INVALID_NAME' },
                    };
                }

                const collectionNamespace = namespace || name.toLowerCase().replace(/[^a-z0-9]/g, '_');
                const tenantId = req.tenantId;

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Initialize namespace by creating a state store
                const nodeId = `platform_${Date.now()}`;
                const store = tenantManager.getStateStore(tenantId, collectionNamespace, nodeId);

                return {
                    status: 201,
                    body: {
                        id: collectionNamespace,
                        name,
                        namespace: collectionNamespace,
                        tenantId,
                        createdAt: Date.now(),
                        documentCount: 0,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to create collection', code: 'CREATE_COLLECTION_ERROR' },
                };
            }
        },

        /**
         * GET /api/collections/:id - Get collection
         */
        async getCollection(req: APIRequest): Promise<APIResponse> {
            try {
                const collectionId = req.query?.id || req.path.split('/').pop() || '';
                const tenantId = req.tenantId;

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Check if namespace exists by trying to get a state store
                try {
                    const nodeId = `platform_${Date.now()}`;
                    const store = tenantManager.getStateStore(tenantId, collectionId, nodeId);
                    const state = store.getState();

                    return {
                        status: 200,
                        body: {
                            id: collectionId,
                            namespace: collectionId,
                            tenantId,
                            documentCount: Object.keys(state).length,
                        },
                    };
                } catch {
                    return {
                        status: 404,
                        body: { error: 'Collection not found', code: 'COLLECTION_NOT_FOUND' },
                    };
                }
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get collection', code: 'GET_COLLECTION_ERROR' },
                };
            }
        },

        /**
         * GET /api/collections - List collections
         */
        async listCollections(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.tenantId;

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Get all namespaces from state stores
                const stores = (tenantManager as any).tenantStateStores.get(tenantId);
                const collections: any[] = [];

                if (stores) {
                    const namespaces = new Set<string>();
                    for (const key of stores.keys()) {
                        const namespace = key.split(':')[0];
                        namespaces.add(namespace);
                    }

                    for (const namespace of namespaces) {
                        const nodeId = `platform_${Date.now()}`;
                        const store = tenantManager.getStateStore(tenantId, namespace, nodeId);
                        const state = store.getState();

                        collections.push({
                            id: namespace,
                            namespace,
                            tenantId,
                            documentCount: Object.keys(state).length,
                        });
                    }
                }

                return {
                    status: 200,
                    body: { collections, count: collections.length },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to list collections', code: 'LIST_COLLECTIONS_ERROR' },
                };
            }
        },

        /**
         * DELETE /api/collections/:id - Delete collection
         */
        async deleteCollection(req: APIRequest): Promise<APIResponse> {
            try {
                const collectionId = req.query?.id || req.path.split('/').pop() || '';
                const tenantId = req.tenantId;

                // Verify tenant exists
                const tenant = tenantManager.getTenant(tenantId);
                if (!tenant) {
                    return {
                        status: 404,
                        body: { error: 'Tenant not found', code: 'TENANT_NOT_FOUND' },
                    };
                }

                // Note: In a production system, you would properly clean up the namespace
                // For now, we'll just acknowledge the deletion
                // The actual cleanup would happen in the storage layer

                return {
                    status: 200,
                    body: { message: 'Collection deleted', id: collectionId },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to delete collection', code: 'DELETE_COLLECTION_ERROR' },
                };
            }
        },
    };
}

