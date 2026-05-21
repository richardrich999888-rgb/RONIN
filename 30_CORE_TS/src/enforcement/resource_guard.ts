/**
 * KAIRON - Resource Guard
 * Enforce resource limits (size, depth, compute time)
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { CausalOperation } from '../runtime';
import { Value } from '../types';
import { InputValidator, ValidationConfig } from '../security/InputValidator';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface ResourceLimits {
    maxValueSize: number;      // bytes
    maxListDepth: number;       // nesting level
    maxMapEntries: number;      // map size
    maxComputeMs: number;       // milliseconds
    maxKeyLength: number;       // characters
}

export interface ResourceGuardResult {
    allowed: boolean;
    reason?: string;
    limits?: {
        valueSize: number;
        depth: number;
        mapEntries: number;
    };
}

// ═══════════════════════════════════════════════════════════════════════════════
// RESOURCE GUARD
// ═══════════════════════════════════════════════════════════════════════════════

export class ResourceGuard {
    private limits: ResourceLimits;
    private validator: InputValidator;

    constructor(limits: Partial<ResourceLimits> = {}) {
        this.limits = {
            maxValueSize: limits.maxValueSize ?? 1024 * 1024, // 1MB
            maxListDepth: limits.maxListDepth ?? 32,
            maxMapEntries: limits.maxMapEntries ?? 10000,
            maxComputeMs: limits.maxComputeMs ?? 5000, // 5 seconds
            maxKeyLength: limits.maxKeyLength ?? 256
        };

        // Reuse InputValidator for key and value validation
        this.validator = new InputValidator({
            maxKeyLength: this.limits.maxKeyLength,
            maxValueSize: this.limits.maxValueSize,
            maxNestingDepth: this.limits.maxListDepth
        });
    }

    /**
     * Check resource limits before operation execution
     */
    async checkLimits(operation: CausalOperation): Promise<ResourceGuardResult> {
        // 1. Check key length
        const keyResult = this.validator.validateKey(operation.key);
        if (!keyResult.valid) {
            return {
                allowed: false,
                reason: `Key validation failed: ${keyResult.errors.join(', ')}`
            };
        }

        // 2. Check value size
        const valueSize = this.checkValueSize(operation.payload, this.limits.maxValueSize);
        if (!valueSize.valid) {
            return {
                allowed: false,
                reason: `Value size ${valueSize.size} exceeds limit ${this.limits.maxValueSize} bytes`,
                limits: {
                    valueSize: valueSize.size,
                    depth: 0,
                    mapEntries: 0
                }
            };
        }

        // 3. Check depth
        const depth = this.checkDepth(operation.payload, this.limits.maxListDepth);
        if (!depth.valid) {
            return {
                allowed: false,
                reason: `Value depth ${depth.depth} exceeds limit ${this.limits.maxListDepth}`,
                limits: {
                    valueSize: valueSize.size,
                    depth: depth.depth,
                    mapEntries: 0
                }
            };
        }

        // 4. Check map entries (if applicable)
        const mapEntries = this.checkMapEntries(operation.payload, this.limits.maxMapEntries);
        if (!mapEntries.valid) {
            return {
                allowed: false,
                reason: `Map entries ${mapEntries.count} exceeds limit ${this.limits.maxMapEntries}`,
                limits: {
                    valueSize: valueSize.size,
                    depth: depth.depth,
                    mapEntries: mapEntries.count
                }
            };
        }

        return {
            allowed: true,
            limits: {
                valueSize: valueSize.size,
                depth: depth.depth,
                mapEntries: mapEntries.count
            }
        };
    }

    /**
     * Check value size
     */
    private checkValueSize(value: Value, maxSize: number): { valid: boolean; size: number } {
        const size = this.calculateValueSize(value);
        return {
            valid: size <= maxSize,
            size
        };
    }

    /**
     * Check value depth
     */
    private checkDepth(value: Value, maxDepth: number): { valid: boolean; depth: number } {
        const depth = this.calculateDepth(value);
        return {
            valid: depth <= maxDepth,
            depth
        };
    }

    /**
     * Check map entries
     */
    private checkMapEntries(value: Value, maxEntries: number): { valid: boolean; count: number } {
        const count = this.countMapEntries(value);
        return {
            valid: count <= maxEntries,
            count
        };
    }

    /**
     * Calculate value size in bytes
     */
    private calculateValueSize(value: Value): number {
        return JSON.stringify(value).length;
    }

    /**
     * Calculate value depth
     */
    private calculateDepth(value: Value, currentDepth: number = 0): number {
        if (value.type === 'list') {
            let maxChildDepth = currentDepth;
            for (const element of value.elements) {
                maxChildDepth = Math.max(maxChildDepth, this.calculateDepth(element, currentDepth + 1));
            }
            return maxChildDepth;
        } else if (value.type === 'map') {
            let maxChildDepth = currentDepth;
            for (const [_, childValue] of value.entries) {
                maxChildDepth = Math.max(maxChildDepth, this.calculateDepth(childValue, currentDepth + 1));
            }
            return maxChildDepth;
        }
        return currentDepth;
    }

    /**
     * Count total map entries recursively
     */
    private countMapEntries(value: Value): number {
        if (value.type === 'map') {
            let count = value.entries.size;
            for (const [_, childValue] of value.entries) {
                count += this.countMapEntries(childValue);
            }
            return count;
        } else if (value.type === 'list') {
            let count = 0;
            for (const element of value.elements) {
                count += this.countMapEntries(element);
            }
            return count;
        }
        return 0;
    }

    /**
     * Execute with compute timeout
     */
    async executeWithTimeout<T>(fn: () => Promise<T>, timeoutMs?: number): Promise<T> {
        const timeout = timeoutMs ?? this.limits.maxComputeMs;

        return Promise.race([
            fn(),
            new Promise<T>((_, reject) =>
                setTimeout(() => reject(new Error(`Computation exceeded ${timeout}ms timeout`)), timeout)
            )
        ]);
    }

    /**
     * Update limits
     */
    updateLimits(newLimits: Partial<ResourceLimits>): void {
        this.limits = { ...this.limits, ...newLimits };

        // Update validator config
        this.validator = new InputValidator({
            maxKeyLength: this.limits.maxKeyLength,
            maxValueSize: this.limits.maxValueSize,
            maxNestingDepth: this.limits.maxListDepth
        });
    }

    /**
     * Get current limits
     */
    getLimits(): ResourceLimits {
        return { ...this.limits };
    }

    /**
     * Get statistics
     */
    getStats(): ResourceLimits {
        return this.getLimits();
    }
}
