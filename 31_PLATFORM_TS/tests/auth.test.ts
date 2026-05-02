/**
 * KAIRON Platform - Authentication Tests
 * Comprehensive tests for authentication and authorization
 */

import { AuthService } from '../src/auth/auth_service';

describe('AuthService', () => {
    let authService: AuthService;

    beforeEach(() => {
        authService = new AuthService({
            jwtSecret: 'test-secret-key',
            jwtExpiresIn: '1h',
        });
    });

    describe('createUser', () => {
        it('should create user with default role', async () => {
            const user = await authService.createUser('tenant1', 'user@test.com', 'Test User');

            expect(user).toBeDefined();
            expect(user.email).toBe('user@test.com');
            expect(user.tenantId).toBe('tenant1');
            expect(user.roles.length).toBeGreaterThan(0);
            expect(user.status).toBe('active');
        });

        it('should create user with custom roles', async () => {
            const user = await authService.createUser(
                'tenant1',
                'admin@test.com',
                'Admin User',
                ['admin', 'editor']
            );

            expect(user.roles.length).toBe(2);
            expect(user.roles.some(r => r.name === 'admin')).toBe(true);
        });
    });

    describe('createAPIKey', () => {
        it('should create API key', async () => {
            const apiKey = await authService.createAPIKey('tenant1', {
                name: 'Test API Key',
            });

            expect(apiKey).toBeDefined();
            expect(apiKey.key).toMatch(/^kairon_/);
            expect(apiKey.name).toBe('Test API Key');
            expect(apiKey.tenantId).toBe('tenant1');
            expect(apiKey.status).toBe('active');
        });

        it('should create API key with permissions', async () => {
            const apiKey = await authService.createAPIKey('tenant1', {
                name: 'Restricted Key',
                permissions: [
                    { resource: 'collections:users', actions: ['read'] },
                ],
            });

            expect(apiKey.permissions.length).toBe(1);
        });

        it('should create API key with expiration', async () => {
            const expiresAt = Date.now() + 86400000; // 24 hours
            const apiKey = await authService.createAPIKey('tenant1', {
                name: 'Temporary Key',
                expiresAt,
            });

            expect(apiKey.expiresAt).toBe(expiresAt);
        });
    });

    describe('authenticateAPIKey', () => {
        it('should authenticate valid API key', async () => {
            const apiKey = await authService.createAPIKey('tenant1', {
                name: 'Test Key',
            });

            const result = await authService.authenticateAPIKey(apiKey.key);

            expect('error' in result).toBe(false);
            if (!('error' in result)) {
                expect(result.user.tenantId).toBe('tenant1');
                expect(result.permissions).toBeDefined();
            }
        });

        it('should reject invalid API key', async () => {
            const result = await authService.authenticateAPIKey('invalid_key');

            expect('error' in result).toBe(true);
            if ('error' in result) {
                expect(result.code).toBe('INVALID_KEY');
            }
        });

        it('should reject expired API key', async () => {
            const apiKey = await authService.createAPIKey('tenant1', {
                name: 'Expired Key',
                expiresAt: Date.now() - 1000, // Expired
            });

            const result = await authService.authenticateAPIKey(apiKey.key);

            expect('error' in result).toBe(true);
            if ('error' in result) {
                expect(result.code).toBe('KEY_EXPIRED');
            }
        });

        it('should reject revoked API key', async () => {
            const apiKey = await authService.createAPIKey('tenant1', {
                name: 'Revoked Key',
            });

            await authService.revokeAPIKey(apiKey.id);

            const result = await authService.authenticateAPIKey(apiKey.key);

            expect('error' in result).toBe(true);
            if ('error' in result) {
                expect(result.code).toBe('KEY_REVOKED');
            }
        });
    });

    describe('authorize', () => {
        it('should authorize user with matching permission', async () => {
            const user = await authService.createUser('tenant1', 'user@test.com', 'User', ['editor']);

            const authorized = await authService.authorize(user, 'collections:users', 'read');
            expect(authorized).toBe(true);
        });

        it('should reject user without permission', async () => {
            const user = await authService.createUser('tenant1', 'user@test.com', 'User', ['viewer']);

            const authorized = await authService.authorize(user, 'collections:users', 'write');
            expect(authorized).toBe(false);
        });

        it('should authorize admin with wildcard permission', async () => {
            const user = await authService.createUser('tenant1', 'admin@test.com', 'Admin', ['admin']);

            const authorized = await authService.authorize(user, 'any:resource', 'any:action');
            expect(authorized).toBe(true);
        });
    });

    describe('createToken', () => {
        it('should create JWT token', async () => {
            const user = await authService.createUser('tenant1', 'user@test.com', 'User');
            const token = await authService.createToken(user);

            expect(token).toBeDefined();
            expect(typeof token).toBe('string');
            expect(token.split('.').length).toBe(3); // JWT has 3 parts
        });
    });
});





















