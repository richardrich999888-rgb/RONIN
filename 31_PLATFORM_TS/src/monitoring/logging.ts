/**
 * KAIRON Platform - Structured Logging
 * Winston-based logging with JSON output
 */

import * as winston from 'winston';

export interface LogContext {
    [key: string]: any;
}

export class Logger {
    private logger: winston.Logger;

    constructor(level: string = 'info') {
        this.logger = winston.createLogger({
            level,
            format: winston.format.combine(
                winston.format.timestamp(),
                winston.format.errors({ stack: true }),
                winston.format.json()
            ),
            transports: [
                new winston.transports.Console({
                    format: winston.format.combine(
                        winston.format.colorize(),
                        winston.format.printf(({ timestamp, level, message, ...meta }) => {
                            return `${timestamp} [${level}]: ${message} ${Object.keys(meta).length ? JSON.stringify(meta, null, 2) : ''}`;
                        })
                    ),
                }),
            ],
        });
    }

    /**
     * Log info message
     */
    info(message: string, context?: LogContext): void {
        this.logger.info(message, context);
    }

    /**
     * Log warning message
     */
    warn(message: string, context?: LogContext): void {
        this.logger.warn(message, context);
    }

    /**
     * Log error message
     */
    error(message: string, context?: LogContext): void {
        this.logger.error(message, context);
    }

    /**
     * Log debug message
     */
    debug(message: string, context?: LogContext): void {
        this.logger.debug(message, context);
    }

    /**
     * Create child logger with context
     */
    child(context: LogContext): Logger {
        const childLogger = new Logger(this.logger.level);
        childLogger.logger = this.logger.child(context);
        return childLogger;
    }
}





















