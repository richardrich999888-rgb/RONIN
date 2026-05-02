/**
 * KAIRON - Extension Runtime
 * Practical extension execution system
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HardenedKaironNode } from '../runtime/HardenedKaironNode';
import { V, Value } from '../types';
import { Extension } from './PlatformEcosystem';

export interface ExtensionContext {
    node: HardenedKaironNode;
    nodeId: string;
    extensionId: string;
    config: Record<string, any>;
}

export interface ExtensionResult {
    success: boolean;
    result?: Value;
    error?: string;
    executionTime: number;
}

export type ExtensionFunction = (context: ExtensionContext, ...args: Value[]) => Promise<Value> | Value;

export class ExtensionRuntime {
    private extensions: Map<string, ExtensionFunction> = new Map();
    private executionStats: Map<string, { executions: number; errors: number; totalTime: number }> = new Map();

    /**
     * Register an extension function
     */
    registerExtension(extensionId: string, fn: ExtensionFunction): void {
        this.extensions.set(extensionId, fn);
        this.executionStats.set(extensionId, {
            executions: 0,
            errors: 0,
            totalTime: 0
        });
    }

    /**
     * Execute an extension
     */
    async executeExtension(
        extensionId: string,
        context: ExtensionContext,
        ...args: Value[]
    ): Promise<ExtensionResult> {
        const fn = this.extensions.get(extensionId);
        if (!fn) {
            return {
                success: false,
                error: `Extension ${extensionId} not found`,
                executionTime: 0
            };
        }

        const startTime = Date.now();
        const stats = this.executionStats.get(extensionId)!;

        try {
            const result = await fn(context, ...args);
            const executionTime = Date.now() - startTime;

            stats.executions++;
            stats.totalTime += executionTime;

            return {
                success: true,
                result,
                executionTime
            };
        } catch (error) {
            const executionTime = Date.now() - startTime;
            stats.errors++;
            stats.totalTime += executionTime;

            return {
                success: false,
                error: error instanceof Error ? error.message : String(error),
                executionTime
            };
        }
    }

    /**
     * Load extension from marketplace extension
     */
    async loadExtension(extension: Extension, context: ExtensionContext): Promise<void> {
        try {
            // In production, would compile/load extension code safely
            // For now, register a placeholder function
            const fn: ExtensionFunction = async (ctx, ...args) => {
                // Extension would execute here
                // For demo, return a success value
                return V.scalar('extension_executed');
            };

            this.registerExtension(extension.id, fn);
        } catch (error) {
            throw new Error(`Failed to load extension ${extension.id}: ${error instanceof Error ? error.message : String(error)}`);
        }
    }

    /**
     * Get extension execution statistics
     */
    getStats(extensionId?: string): Map<string, { executions: number; errors: number; averageTime: number }> {
        const stats = new Map<string, { executions: number; errors: number; averageTime: number }>();

        for (const [id, stat] of this.executionStats.entries()) {
            if (extensionId && id !== extensionId) {
                continue;
            }

            stats.set(id, {
                executions: stat.executions,
                errors: stat.errors,
                averageTime: stat.executions > 0 ? stat.totalTime / stat.executions : 0
            });
        }

        return stats;
    }

    /**
     * Check if extension is registered
     */
    isRegistered(extensionId: string): boolean {
        return this.extensions.has(extensionId);
    }
}




















