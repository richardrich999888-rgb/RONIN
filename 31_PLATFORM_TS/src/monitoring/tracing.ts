/**
 * KAIRON Platform - Distributed Tracing
 * OpenTelemetry integration for observability
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { NodeSDK } from '@opentelemetry/sdk-node';
import { getNodeAutoInstrumentations } from '@opentelemetry/auto-instrumentations-node';
import { Resource } from '@opentelemetry/resources';
import { SemanticResourceAttributes } from '@opentelemetry/semantic-conventions';
import { OTLPTraceExporter } from '@opentelemetry/exporter-otlp-http';
import { PeriodicExportingMetricReader, ConsoleMetricExporter } from '@opentelemetry/sdk-metrics';
import { trace, context, Span, SpanKind, SpanStatusCode } from '@opentelemetry/api';

export interface TracingConfig {
    serviceName?: string;
    serviceVersion?: string;
    otlpEndpoint?: string;
    otlpHeaders?: Record<string, string>;
    enabled?: boolean;
    consoleExporter?: boolean;
}

export class TracingService {
    private sdk: NodeSDK | null = null;
    private config: TracingConfig;
    private tracer: ReturnType<typeof trace.getTracer>;

    constructor(config: TracingConfig = {}) {
        this.config = {
            serviceName: config.serviceName || 'kairon-platform',
            serviceVersion: config.serviceVersion || '1.0.0',
            otlpEndpoint: config.otlpEndpoint || process.env.OTEL_EXPORTER_OTLP_ENDPOINT,
            enabled: config.enabled !== false,
            consoleExporter: config.consoleExporter || false,
            ...config,
        };

        this.tracer = trace.getTracer(this.config.serviceName!, this.config.serviceVersion);

        if (this.config.enabled) {
            this.initialize();
        }
    }

    /**
     * Initialize OpenTelemetry SDK
     */
    private initialize(): void {
        const resource = new Resource({
            [SemanticResourceAttributes.SERVICE_NAME]: this.config.serviceName,
            [SemanticResourceAttributes.SERVICE_VERSION]: this.config.serviceVersion,
            [SemanticResourceAttributes.DEPLOYMENT_ENVIRONMENT]: process.env.NODE_ENV || 'development',
        });

        const traceExporter = this.config.otlpEndpoint
            ? new OTLPTraceExporter({
                url: `${this.config.otlpEndpoint}/v1/traces`,
                headers: this.config.otlpHeaders,
            })
            : undefined;

        const metricReader = new PeriodicExportingMetricReader({
            exporter: this.config.consoleExporter
                ? new ConsoleMetricExporter()
                : traceExporter
                ? new OTLPTraceExporter({
                    url: `${this.config.otlpEndpoint}/v1/metrics`,
                    headers: this.config.otlpHeaders,
                })
                : new ConsoleMetricExporter(),
            exportIntervalMillis: 60000, // Export every minute
        });

        this.sdk = new NodeSDK({
            resource,
            traceExporter,
            metricReader,
            instrumentations: [getNodeAutoInstrumentations()],
        });

        this.sdk.start();
    }

    /**
     * Create a span
     */
    startSpan(name: string, kind: SpanKind = SpanKind.INTERNAL, attributes?: Record<string, any>): Span {
        const span = this.tracer.startSpan(name, {
            kind,
            attributes,
        });
        return span;
    }

    /**
     * Execute function within a span
     */
    async withSpan<T>(
        name: string,
        fn: (span: Span) => Promise<T>,
        kind: SpanKind = SpanKind.INTERNAL,
        attributes?: Record<string, any>
    ): Promise<T> {
        const span = this.startSpan(name, kind, attributes);
        
        try {
            const result = await fn(span);
            span.setStatus({ code: SpanStatusCode.OK });
            return result;
        } catch (error: any) {
            span.setStatus({
                code: SpanStatusCode.ERROR,
                message: error.message,
            });
            span.recordException(error);
            throw error;
        } finally {
            span.end();
        }
    }

    /**
     * Add event to current span
     */
    addEvent(name: string, attributes?: Record<string, any>): void {
        const span = trace.getActiveSpan();
        if (span) {
            span.addEvent(name, attributes);
        }
    }

    /**
     * Set attribute on current span
     */
    setAttribute(key: string, value: any): void {
        const span = trace.getActiveSpan();
        if (span) {
            span.setAttribute(key, value);
        }
    }

    /**
     * Shutdown tracing
     */
    async shutdown(): Promise<void> {
        if (this.sdk) {
            await this.sdk.shutdown();
        }
    }
}

// Singleton instance
let tracingService: TracingService | null = null;

/**
 * Initialize tracing service
 */
export function initializeTracing(config?: TracingConfig): TracingService {
    if (!tracingService) {
        tracingService = new TracingService(config);
    }
    return tracingService;
}

/**
 * Get tracing service instance
 */
export function getTracingService(): TracingService {
    if (!tracingService) {
        return initializeTracing();
    }
    return tracingService;
}




















