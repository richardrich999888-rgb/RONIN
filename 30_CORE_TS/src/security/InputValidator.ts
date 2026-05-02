/**
 * KAIRON - Input Validation and Sanitization
 * Comprehensive input validation for security hardening
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value } from '../types';

export interface ValidationConfig {
    maxKeyLength: number;
    maxValueSize: number; // bytes
    maxOperationSize: number; // bytes
    allowedKeyPattern?: RegExp;
    disallowedKeyPatterns?: RegExp[];
    reservedKeyPrefixes?: string[];
    maxNestingDepth?: number;
}

export interface ValidationResult {
    valid: boolean;
    errors: string[];
    warnings: string[];
}

export class InputValidator {
    private config: Omit<Required<ValidationConfig>, 'allowedKeyPattern'> & { allowedKeyPattern?: RegExp };

    constructor(config: Partial<ValidationConfig> = {}) {
        this.config = {
            maxKeyLength: config.maxKeyLength ?? 1000,
            maxValueSize: config.maxValueSize ?? 10 * 1024 * 1024, // 10MB
            maxOperationSize: config.maxOperationSize ?? 10 * 1024 * 1024, // 10MB
            allowedKeyPattern: config.allowedKeyPattern,
            disallowedKeyPatterns: config.disallowedKeyPatterns ?? [
                /[<>\"'&]/g, // HTML/XML special chars
                /[\x00-\x1F\x7F]/g, // Control characters
                /\.\./g, // Path traversal
                /^\/|\\/g // Absolute paths
            ],
            reservedKeyPrefixes: config.reservedKeyPrefixes ?? ['__'],
            maxNestingDepth: config.maxNestingDepth ?? 100
        };
    }

    /**
     * Validate key
     */
    validateKey(key: string): ValidationResult {
        const errors: string[] = [];
        const warnings: string[] = [];

        // Type check
        if (typeof key !== 'string') {
            errors.push('Key must be a string');
            return { valid: false, errors, warnings };
        }

        // Empty check
        if (key.length === 0) {
            errors.push('Key cannot be empty');
            return { valid: false, errors, warnings };
        }

        // Length check
        if (key.length > this.config.maxKeyLength) {
            errors.push(`Key length exceeds maximum (${this.config.maxKeyLength} characters)`);
        }

        // Reserved prefix check
        for (const prefix of this.config.reservedKeyPrefixes) {
            if (key.startsWith(prefix)) {
                errors.push(`Key cannot start with reserved prefix '${prefix}'`);
            }
        }

        // Pattern checks
        if (this.config.allowedKeyPattern && !this.config.allowedKeyPattern.test(key)) {
            errors.push(`Key does not match allowed pattern`);
        }

        for (const pattern of this.config.disallowedKeyPatterns) {
            if (pattern.test(key)) {
                errors.push(`Key contains disallowed characters or patterns`);
                break;
            }
        }

        // Warning for long keys
        if (key.length > 100) {
            warnings.push('Key is unusually long');
        }

        return {
            valid: errors.length === 0,
            errors,
            warnings
        };
    }

    /**
     * Validate value
     */
    validateValue(value: Value, depth: number = 0): ValidationResult {
        const errors: string[] = [];
        const warnings: string[] = [];

        // Check nesting depth
        if (depth > this.config.maxNestingDepth) {
            errors.push(`Value nesting depth exceeds maximum (${this.config.maxNestingDepth})`);
            return { valid: false, errors, warnings };
        }

        // Calculate size
        const size = this.calculateValueSize(value);
        if (size > this.config.maxValueSize) {
            errors.push(`Value size exceeds maximum (${this.config.maxValueSize} bytes)`);
        }

        // Type-specific validation
        switch (value.type) {
            case 'scalar':
                this.validateScalar(value, errors, warnings);
                break;
            case 'list':
                for (const element of value.elements) {
                    const result = this.validateValue(element, depth + 1);
                    if (!result.valid) {
                        errors.push(...result.errors);
                    }
                    warnings.push(...result.warnings);
                }
                break;
            case 'map':
                for (const [key, val] of value.entries) {
                    const keyResult = this.validateKey(key);
                    if (!keyResult.valid) {
                        errors.push(`Invalid map key '${key}': ${keyResult.errors.join(', ')}`);
                    }
                    const valResult = this.validateValue(val, depth + 1);
                    if (!valResult.valid) {
                        errors.push(...valResult.errors);
                    }
                    warnings.push(...valResult.warnings);
                }
                break;
            case 'document':
                for (const [key, val] of value.fields) {
                    const keyResult = this.validateKey(key);
                    if (!keyResult.valid) {
                        errors.push(`Invalid document field '${key}': ${keyResult.errors.join(', ')}`);
                    }
                    const valResult = this.validateValue(val, depth + 1);
                    if (!valResult.valid) {
                        errors.push(...valResult.errors);
                    }
                    warnings.push(...valResult.warnings);
                }
                break;
        }

        return {
            valid: errors.length === 0,
            errors,
            warnings
        };
    }

    /**
     * Validate scalar value
     */
    private validateScalar(value: { type: 'scalar'; value: number | string | boolean | null }, errors: string[], warnings: string[]): void {
        if (value.value === null) return;
        if (typeof value.value === 'string') {
            // Check for potential injection patterns
            const suspiciousPatterns = [
                /<script/i,
                /javascript:/i,
                /on\w+\s*=/i,
                /eval\s*\(/i,
                /expression\s*\(/i
            ];

            for (const pattern of suspiciousPatterns) {
                if (pattern.test(value.value)) {
                    warnings.push('Scalar value contains potentially suspicious content');
                    break;
                }
            }

            // Check for very long strings
            if (value.value.length > 100000) {
                warnings.push('Scalar string is unusually long');
            }
        } else if (typeof value.value === 'number') {
            // Check for invalid numbers
            if (!isFinite(value.value)) {
                errors.push('Scalar number must be finite');
            }
            if (Math.abs(value.value) > Number.MAX_SAFE_INTEGER) {
                warnings.push('Scalar number exceeds safe integer range');
            }
        }
    }

    /**
     * Calculate value size in bytes
     */
    private calculateValueSize(value: Value): number {
        try {
            return new Blob([JSON.stringify(value)]).size;
        } catch {
            // Fallback for environments without Blob
            return JSON.stringify(value).length * 2; // Rough estimate (UTF-16)
        }
    }

    /**
     * Sanitize key (remove dangerous characters)
     */
    sanitizeKey(key: string): string {
        let sanitized = key;

        // Remove control characters
        sanitized = sanitized.replace(/[\x00-\x1F\x7F]/g, '');

        // Remove HTML/XML special characters
        sanitized = sanitized.replace(/[<>\"'&]/g, '');

        // Remove path traversal patterns
        sanitized = sanitized.replace(/\.\./g, '');

        // Remove leading/trailing whitespace
        sanitized = sanitized.trim();

        // Truncate if too long
        if (sanitized.length > this.config.maxKeyLength) {
            sanitized = sanitized.substring(0, this.config.maxKeyLength);
        }

        return sanitized;
    }

    /**
     * Sanitize scalar value
     */
    sanitizeScalar(value: string): string {
        // Remove null bytes
        let sanitized = value.replace(/\x00/g, '');

        // Escape HTML entities (basic)
        sanitized = sanitized
            .replace(/&/g, '&amp;')
            .replace(/</g, '&lt;')
            .replace(/>/g, '&gt;')
            .replace(/"/g, '&quot;')
            .replace(/'/g, '&#x27;');

        return sanitized;
    }

    /**
     * Validate operation size
     */
    validateOperationSize(operation: { key: string; payload: Value }): ValidationResult {
        const errors: string[] = [];
        const warnings: string[] = [];

        const keySize = new Blob([operation.key]).size;
        const valueResult = this.validateValue(operation.payload);
        
        if (!valueResult.valid) {
            errors.push(...valueResult.errors);
        }
        warnings.push(...valueResult.warnings);

        const totalSize = keySize + this.calculateValueSize(operation.payload);
        if (totalSize > this.config.maxOperationSize) {
            errors.push(`Operation size exceeds maximum (${this.config.maxOperationSize} bytes)`);
        }

        return {
            valid: errors.length === 0,
            errors,
            warnings
        };
    }
}




















