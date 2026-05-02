/**
 * KAIRON Platform - API Gateway
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * Request routing, middleware, rate limiting, load balancing
 */

import { Request, Response, NextFunction } from 'express';
import { APIRequest, APIResponse } from '../types';
import { AuthService } from '../auth/auth_service';
import { RateLimiter } from './rate_limiter';
import { MetricsCollector } from '../monitoring/metrics';
import { Logger } from '../monitoring/logging';

export interface GatewayConfig {
    authService: AuthService;
    rateLimiter: RateLimiter;
    metrics: MetricsCollector;
    logger: Logger;
}

export type Middleware = (req: APIRequest, res: Response, next: NextFunction) => Promise<void> | void;
export type Handler = (req: APIRequest, res: Response) => Promise<APIResponse> | APIResponse;

interface RoutePattern {
    pattern: string;
    regex: RegExp;
    paramNames: string[];
    handler: Handler;
}

export class APIGateway {
    private routes: Map<string, Map<string, Handler>> = new Map();
    private routePatterns: Map<string, RoutePattern[]> = new Map();
    private middleware: Middleware[] = [];
    private config: GatewayConfig;

    constructor(config: GatewayConfig) {
        this.config = config;
        this.setupDefaultMiddleware();
    }

    /**
     * Add middleware
     */
    addMiddleware(middleware: Middleware): void {
        this.middleware.push(middleware);
    }

    /**
     * Add route
     */
    addRoute(method: string, path: string, handler: Handler): void {
        const normalizedPath = this.normalizePath(path);

        // Check if path has parameters (e.g., :id)
        if (path.includes(':')) {
            // Store as pattern route
            const methodUpper = method.toUpperCase();
            if (!this.routePatterns.has(methodUpper)) {
                this.routePatterns.set(methodUpper, []);
            }

            const pattern = this.normalizePath(path);
            const { regex, paramNames } = this.parseRoutePattern(pattern);

            this.routePatterns.get(methodUpper)!.push({
                pattern,
                regex,
                paramNames,
                handler,
            });
        } else {
            // Store as exact route
            if (!this.routes.has(normalizedPath)) {
                this.routes.set(normalizedPath, new Map());
            }
            this.routes.get(normalizedPath)!.set(method.toUpperCase(), handler);
        }
    }

    /**
     * Handle request
     */
    async handleRequest(req: Request, res: Response): Promise<void> {
        const startTime = Date.now();
        const apiReq = this.convertRequest(req);

        try {
            // Run middleware chain
            for (const middleware of this.middleware) {
                await middleware(apiReq, res, () => { });
            }

            // Find route
            const routeMatch = this.findHandler(apiReq.method, apiReq.path);
            if (!routeMatch) {
                res.status(404).json({ error: 'Not found', code: 'NOT_FOUND' });
                return;
            }

            // Extract path parameters and add to request
            if (routeMatch.params) {
                Object.assign(apiReq.query || {}, routeMatch.params);
            }

            // Execute handler
            const apiRes = await routeMatch.handler(apiReq, res);

            // Send response
            res.status(apiRes.status);
            if (apiRes.headers) {
                Object.entries(apiRes.headers).forEach(([key, value]) => {
                    res.setHeader(key, value);
                });
            }
            res.json(apiRes.body);

            // Record metrics
            const duration = Date.now() - startTime;
            this.config.metrics.recordHistogram('request_duration', duration, {
                method: apiReq.method,
                path: apiReq.path,
                status: apiRes.status.toString(),
            });

        } catch (error: any) {
            this.config.logger.error('Gateway error', { error: error.message, stack: error.stack });

            res.status(500).json({
                error: 'Internal server error',
                code: 'INTERNAL_ERROR',
            });

            this.config.metrics.incrementCounter('request_errors', {
                method: apiReq.method,
                path: apiReq.path,
            });
        }
    }

    // Private helpers

    private setupDefaultMiddleware(): void {
        // CORS middleware
        this.addMiddleware(async (req, res, next) => {
            res.setHeader('Access-Control-Allow-Origin', '*');
            res.setHeader('Access-Control-Allow-Methods', 'GET, POST, PUT, DELETE, OPTIONS');
            res.setHeader('Access-Control-Allow-Headers', 'Content-Type, Authorization');

            if (req.method === 'OPTIONS') {
                res.status(200).end();
                return;
            }
            next();
        });

        // Authentication middleware
        this.addMiddleware(async (req, res, next) => {
            // Skip auth for health check
            if (req.path === '/health' || req.path === '/api/health') {
                return next();
            }

            const authHeader = req.headers['authorization'];
            if (!authHeader) {
                res.status(401).json({ error: 'Unauthorized', code: 'NO_AUTH' });
                return;
            }

            const [scheme, credential] = authHeader.split(' ', 2);

            let authResult;
            if (scheme?.toLowerCase() === 'bearer') {
                authResult = await this.config.authService.authenticateJWT(credential);
            } else if (scheme?.toLowerCase() === 'apikey') {
                authResult = await this.config.authService.authenticateAPIKey(credential);
            } else {
                res.status(401).json({ error: 'Invalid auth scheme', code: 'INVALID_SCHEME' });
                return;
            }

            if ('error' in authResult) {
                res.status(401).json(authResult);
                return;
            }

            // Attach user and tenant to request
            req.tenantId = authResult.tenant.id;
            req.userId = authResult.user.id;
            next();
        });

        // Rate limiting middleware
        this.addMiddleware(async (req, res, next) => {
            const tenantId = req.tenantId || 'anonymous';
            const allowed = await this.config.rateLimiter.checkLimit(tenantId, req.path);

            if (!allowed) {
                res.status(429).json({
                    error: 'Rate limit exceeded',
                    code: 'RATE_LIMIT_EXCEEDED',
                });
                return;
            }
            next();
        });

        // Logging middleware
        this.addMiddleware(async (req, res, next) => {
            this.config.logger.info('Request', {
                method: req.method,
                path: req.path,
                tenantId: req.tenantId,
                userId: req.userId,
            });
            next();
        });
    }

    private convertRequest(req: Request): APIRequest {
        return {
            method: req.method,
            path: req.path,
            headers: req.headers as Record<string, string>,
            body: req.body,
            query: req.query as Record<string, string>,
            tenantId: (req as any).tenantId || '',
            userId: (req as any).userId,
        };
    }

    private findHandler(method: string, path: string): { handler: Handler; params?: Record<string, string> } | null {
        const normalizedPath = this.normalizePath(path);
        const methodUpper = method.toUpperCase();

        // Try exact match first
        const route = this.routes.get(normalizedPath);
        const exactHandler = route?.get(methodUpper);
        if (exactHandler) {
            return { handler: exactHandler };
        }

        // Try pattern matching
        const patterns = this.routePatterns.get(methodUpper) || [];
        for (const routePattern of patterns) {
            const match = normalizedPath.match(routePattern.regex);
            if (match) {
                const params: Record<string, string> = {};
                routePattern.paramNames.forEach((name, index) => {
                    params[name] = match[index + 1];
                });
                return { handler: routePattern.handler, params };
            }
        }

        return null;
    }

    private normalizePath(path: string): string {
        // Remove query string and normalize
        return path.split('?')[0].replace(/\/$/, '') || '/';
    }

    private parseRoutePattern(pattern: string): { regex: RegExp; paramNames: string[] } {
        const paramNames: string[] = [];
        const regexPattern = pattern.replace(/:(\w+)/g, (match, paramName) => {
            paramNames.push(paramName);
            return '([^/]+)';
        });

        return {
            regex: new RegExp(`^${regexPattern}$`),
            paramNames,
        };
    }
}

// Extend Express Request type
declare global {
    namespace Express {
        interface Request {
            tenantId?: string;
            userId?: string;
        }
    }
}


