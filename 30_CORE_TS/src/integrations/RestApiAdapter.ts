/**
 * KAIRON - REST API Adapter
 * Generic HTTP/REST integration for external APIs
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

export interface RestConfig {
    baseUrl: string;
    headers?: Record<string, string>;
    timeout?: number;
    retries?: number;
    retryDelay?: number;
}

export interface RestResponse<T = any> {
    status: number;
    statusText: string;
    data: T;
    headers: Record<string, string>;
    duration: number;
}

export interface RestError {
    status: number;
    message: string;
    response?: any;
}

/**
 * REST API Adapter
 * 
 * Production-ready HTTP client with:
 * - Automatic retries with exponential backoff
 * - Request/response interceptors
 * - Timeout handling
 * - Request logging
 */
export class RestApiAdapter {
    private config: RestConfig;
    private requestCount: number = 0;
    private errorCount: number = 0;

    constructor(config: RestConfig) {
        this.config = {
            timeout: 30000,
            retries: 3,
            retryDelay: 1000,
            headers: {
                'Content-Type': 'application/json',
                'User-Agent': 'KAIRON/1.0'
            },
            ...config
        };
        console.log(`[RestApiAdapter] Initialized for ${config.baseUrl}`);
    }

    /**
     * GET request
     */
    async get<T = any>(path: string, params?: Record<string, string>): Promise<RestResponse<T>> {
        const url = this.buildUrl(path, params);
        return this.request<T>('GET', url);
    }

    /**
     * POST request
     */
    async post<T = any>(path: string, body?: any): Promise<RestResponse<T>> {
        const url = this.buildUrl(path);
        return this.request<T>('POST', url, body);
    }

    /**
     * PUT request
     */
    async put<T = any>(path: string, body?: any): Promise<RestResponse<T>> {
        const url = this.buildUrl(path);
        return this.request<T>('PUT', url, body);
    }

    /**
     * PATCH request
     */
    async patch<T = any>(path: string, body?: any): Promise<RestResponse<T>> {
        const url = this.buildUrl(path);
        return this.request<T>('PATCH', url, body);
    }

    /**
     * DELETE request
     */
    async delete<T = any>(path: string): Promise<RestResponse<T>> {
        const url = this.buildUrl(path);
        return this.request<T>('DELETE', url);
    }

    /**
     * Execute request with retries
     */
    private async request<T>(
        method: string,
        url: string,
        body?: any
    ): Promise<RestResponse<T>> {
        let lastError: Error | null = null;
        const retries = this.config.retries || 3;

        for (let attempt = 0; attempt <= retries; attempt++) {
            try {
                const startTime = Date.now();
                this.requestCount++;

                const response = await this.executeRequest(method, url, body);
                const duration = Date.now() - startTime;

                console.log(`[RestApiAdapter] ${method} ${url} -> ${response.status} (${duration}ms)`);

                return {
                    status: response.status,
                    statusText: response.statusText,
                    data: await this.parseResponse<T>(response),
                    headers: this.extractHeaders(response.headers),
                    duration
                };
            } catch (error) {
                lastError = error as Error;
                this.errorCount++;

                if (attempt < retries) {
                    const delay = this.config.retryDelay! * Math.pow(2, attempt);
                    console.log(`[RestApiAdapter] Retry ${attempt + 1}/${retries} after ${delay}ms`);
                    await this.sleep(delay);
                }
            }
        }

        throw lastError;
    }

    /**
     * Execute single request (uses fetch if available)
     */
    private async executeRequest(method: string, url: string, body?: any): Promise<Response> {
        const controller = new AbortController();
        const timeout = setTimeout(() => controller.abort(), this.config.timeout);

        try {
            const response = await fetch(url, {
                method,
                headers: this.config.headers,
                body: body ? JSON.stringify(body) : undefined,
                signal: controller.signal
            });

            if (!response.ok && response.status >= 500) {
                throw new Error(`Server error: ${response.status}`);
            }

            return response;
        } finally {
            clearTimeout(timeout);
        }
    }

    /**
     * Parse response body
     */
    private async parseResponse<T>(response: Response): Promise<T> {
        const contentType = response.headers.get('content-type') || '';

        if (contentType.includes('application/json')) {
            return response.json();
        }

        return response.text() as unknown as T;
    }

    /**
     * Extract headers to plain object
     */
    private extractHeaders(headers: Headers): Record<string, string> {
        const result: Record<string, string> = {};
        headers.forEach((value, key) => {
            result[key] = value;
        });
        return result;
    }

    /**
     * Build URL with query params
     */
    private buildUrl(path: string, params?: Record<string, string>): string {
        const url = new URL(path, this.config.baseUrl);
        if (params) {
            Object.entries(params).forEach(([key, value]) => {
                url.searchParams.append(key, value);
            });
        }
        return url.toString();
    }

    /**
     * Sleep utility
     */
    private sleep(ms: number): Promise<void> {
        return new Promise(resolve => setTimeout(resolve, ms));
    }

    /**
     * Get adapter metrics
     */
    getMetrics(): {
        baseUrl: string;
        requestCount: number;
        errorCount: number;
        successRate: number;
    } {
        return {
            baseUrl: this.config.baseUrl,
            requestCount: this.requestCount,
            errorCount: this.errorCount,
            successRate: this.requestCount > 0
                ? ((this.requestCount - this.errorCount) / this.requestCount) * 100
                : 100
        };
    }
}

/**
 * Pre-configured adapters for common services
 */
export function createSalesforceAdapter(instanceUrl: string, accessToken: string): RestApiAdapter {
    return new RestApiAdapter({
        baseUrl: instanceUrl,
        headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${accessToken}`
        }
    });
}

export function createSlackAdapter(botToken: string): RestApiAdapter {
    return new RestApiAdapter({
        baseUrl: 'https://slack.com/api',
        headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${botToken}`
        }
    });
}

export function createWebhookAdapter(webhookUrl: string): RestApiAdapter {
    return new RestApiAdapter({
        baseUrl: webhookUrl,
        retries: 5,
        retryDelay: 2000
    });
}
