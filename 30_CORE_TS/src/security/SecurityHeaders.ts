/**
 * KAIRON - Security Headers Middleware
 * Adds security headers to HTTP responses
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export interface SecurityHeadersConfig {
    contentSecurityPolicy?: string;
    strictTransportSecurity?: string;
    xContentTypeOptions?: string;
    xFrameOptions?: string;
    xXSSProtection?: string;
    referrerPolicy?: string;
    permissionsPolicy?: string;
}

export const DEFAULT_SECURITY_HEADERS: Required<SecurityHeadersConfig> = {
    contentSecurityPolicy: "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline';",
    strictTransportSecurity: 'max-age=31536000; includeSubDomains',
    xContentTypeOptions: 'nosniff',
    xFrameOptions: 'DENY',
    xXSSProtection: '1; mode=block',
    referrerPolicy: 'strict-origin-when-cross-origin',
    permissionsPolicy: 'geolocation=(), microphone=(), camera=()'
};

export class SecurityHeaders {
    private config: Required<SecurityHeadersConfig>;

    constructor(config: Partial<SecurityHeadersConfig> = {}) {
        this.config = {
            ...DEFAULT_SECURITY_HEADERS,
            ...config
        };
    }

    /**
     * Get all security headers
     */
    getHeaders(): Record<string, string> {
        return {
            'Content-Security-Policy': this.config.contentSecurityPolicy,
            'Strict-Transport-Security': this.config.strictTransportSecurity,
            'X-Content-Type-Options': this.config.xContentTypeOptions,
            'X-Frame-Options': this.config.xFrameOptions,
            'X-XSS-Protection': this.config.xXSSProtection,
            'Referrer-Policy': this.config.referrerPolicy,
            'Permissions-Policy': this.config.permissionsPolicy
        };
    }

    /**
     * Apply headers to response (for Express/Hono/etc)
     */
    applyHeaders(headers: Headers | Record<string, string>): void {
        const securityHeaders = this.getHeaders();

        if (headers instanceof Headers) {
            // Web API Headers
            for (const [key, value] of Object.entries(securityHeaders)) {
                headers.set(key, value);
            }
        } else {
            // Plain object
            Object.assign(headers, securityHeaders);
        }
    }
}

/**
 * Create security headers middleware for Hono
 */
export function createSecurityHeadersMiddleware(config?: Partial<SecurityHeadersConfig>) {
    const securityHeaders = new SecurityHeaders(config);
    const headers = securityHeaders.getHeaders();

    return async (c: any, next: () => Promise<void>) => {
        await next();
        for (const [key, value] of Object.entries(headers)) {
            c.header(key, value);
        }
    };
}




















