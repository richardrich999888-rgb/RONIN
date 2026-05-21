/**
 * KAIRON Platform - API Key Management Routes
 * REST API endpoints for API key operations
 */

import { APIRequest, APIResponse, APIKeyConfig } from '../../../types';
import { KaironPlatform } from '../../../service/platform';

export function createKeyRoutes(platform: KaironPlatform) {
    const authService = platform.getAuthService();

    return {
        /**
         * POST /api/keys - Create API key
         */
        async createAPIKey(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.tenantId;
                const config = req.body as APIKeyConfig;

                if (!config.name || typeof config.name !== 'string') {
                    return {
                        status: 400,
                        body: { error: 'Invalid API key name', code: 'INVALID_NAME' },
                    };
                }

                const apiKey = await authService.createAPIKey(tenantId, config);

                return {
                    status: 201,
                    body: {
                        id: apiKey.id,
                        key: apiKey.key, // Only shown once
                        name: apiKey.name,
                        permissions: apiKey.permissions,
                        createdAt: apiKey.createdAt,
                        expiresAt: apiKey.expiresAt,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to create API key', code: 'CREATE_KEY_ERROR' },
                };
            }
        },

        /**
         * GET /api/keys - List API keys
         */
        async listAPIKeys(req: APIRequest): Promise<APIResponse> {
            try {
                const tenantId = req.tenantId;
                const keys = authService.listAPIKeys(tenantId);

                return {
                    status: 200,
                    body: {
                        keys,
                        count: keys.length,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to list API keys', code: 'LIST_KEYS_ERROR' },
                };
            }
        },

        /**
         * GET /api/keys/:id - Get API key
         */
        async getAPIKey(req: APIRequest): Promise<APIResponse> {
            try {
                const keyId = req.query?.id || req.path.split('/').pop() || '';
                const apiKey = authService.getAPIKey(keyId);

                if (!apiKey) {
                    return {
                        status: 404,
                        body: { error: 'API key not found', code: 'KEY_NOT_FOUND' },
                    };
                }

                // Hide the actual key
                return {
                    status: 200,
                    body: {
                        id: apiKey.id,
                        name: apiKey.name,
                        permissions: apiKey.permissions,
                        createdAt: apiKey.createdAt,
                        lastUsedAt: apiKey.lastUsedAt,
                        expiresAt: apiKey.expiresAt,
                        status: apiKey.status,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get API key', code: 'GET_KEY_ERROR' },
                };
            }
        },

        /**
         * DELETE /api/keys/:id - Revoke API key
         */
        async revokeAPIKey(req: APIRequest): Promise<APIResponse> {
            try {
                const keyId = req.query?.id || req.path.split('/').pop() || '';
                const revoked = await authService.revokeAPIKey(keyId);

                if (!revoked) {
                    return {
                        status: 404,
                        body: { error: 'API key not found', code: 'KEY_NOT_FOUND' },
                    };
                }

                return {
                    status: 200,
                    body: { message: 'API key revoked', id: keyId },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to revoke API key', code: 'REVOKE_KEY_ERROR' },
                };
            }
        },
    };
}

