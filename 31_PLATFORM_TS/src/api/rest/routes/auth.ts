/**
 * KAIRON Platform - Authentication Routes
 * REST API endpoints for authentication operations
 */

import { APIRequest, APIResponse } from '../../../types';
import { KaironPlatform } from '../../../service/platform';

export function createAuthRoutes(platform: KaironPlatform) {
    const authService = platform.getAuthService();

    return {
        /**
         * POST /api/auth/login - Login
         */
        async login(req: APIRequest): Promise<APIResponse> {
            try {
                const { email, password } = req.body as { email: string; password?: string };

                if (!email || typeof email !== 'string') {
                    return {
                        status: 400,
                        body: { error: 'Invalid email', code: 'INVALID_EMAIL' },
                    };
                }

                // Note: In production, you would verify the password
                // For now, we'll create or get a user
                // This is a simplified implementation

                // Get or create user
                let user = authService.getUser(email);
                if (!user) {
                    // Create a temporary user for demo purposes
                    // In production, this would come from a database
                    user = await authService.createUser('default_tenant', email, email, ['user']);
                }

                // Create JWT token
                const token = await authService.createToken(user);

                return {
                    status: 200,
                    body: {
                        token,
                        user: {
                            id: user.id,
                            email: user.email,
                            name: user.name,
                            roles: user.roles.map(r => r.name),
                        },
                        expiresIn: '24h',
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to login', code: 'LOGIN_ERROR' },
                };
            }
        },

        /**
         * POST /api/auth/refresh - Refresh token
         */
        async refresh(req: APIRequest): Promise<APIResponse> {
            try {
                const authHeader = req.headers['authorization'] || '';
                const [scheme, token] = authHeader.split(' ', 2);

                if (scheme?.toLowerCase() !== 'bearer' || !token) {
                    return {
                        status: 401,
                        body: { error: 'Invalid authorization header', code: 'INVALID_AUTH' },
                    };
                }

                // Verify current token
                const authResult = await authService.authenticateJWT(token);
                if ('error' in authResult) {
                    return {
                        status: 401,
                        body: authResult,
                    };
                }

                // Create new token
                const newToken = await authService.createToken(authResult.user);

                return {
                    status: 200,
                    body: {
                        token: newToken,
                        expiresIn: '24h',
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to refresh token', code: 'REFRESH_ERROR' },
                };
            }
        },

        /**
         * POST /api/auth/logout - Logout
         */
        async logout(req: APIRequest): Promise<APIResponse> {
            try {
                // In production, you would invalidate the token
                // For now, we'll just acknowledge the logout
                return {
                    status: 200,
                    body: { message: 'Logged out successfully' },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to logout', code: 'LOGOUT_ERROR' },
                };
            }
        },

        /**
         * GET /api/auth/me - Get current user
         */
        async getCurrentUser(req: APIRequest): Promise<APIResponse> {
            try {
                const userId = req.userId;
                if (!userId) {
                    return {
                        status: 401,
                        body: { error: 'Not authenticated', code: 'NOT_AUTHENTICATED' },
                    };
                }

                const user = authService.getUser(userId);
                if (!user) {
                    return {
                        status: 404,
                        body: { error: 'User not found', code: 'USER_NOT_FOUND' },
                    };
                }

                return {
                    status: 200,
                    body: {
                        id: user.id,
                        email: user.email,
                        name: user.name,
                        tenantId: user.tenantId,
                        roles: user.roles.map(r => r.name),
                        createdAt: user.createdAt,
                    },
                };
            } catch (error: any) {
                return {
                    status: 500,
                    body: { error: error.message || 'Failed to get user', code: 'GET_USER_ERROR' },
                };
            }
        },
    };
}




















