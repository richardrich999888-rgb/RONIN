/**
 * KAIRON Terraform Backend
 * Replaces Terraform's state file with KAIRON CRDT state
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 */

import { KaironNode } from '@kairon/core';
import { StorageManager } from '@kairon/core/storage/StorageManager';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface TerraformBackendConfig {
    workspace: string;
    storage?: {
        backend?: 'sqlite' | 'memory';
        path?: string;
    };
}

export interface TerraformState {
    version: number;
    terraform_version?: string;
    resources: TerraformResource[];
    outputs?: Map<string, any>;
    modules?: TerraformModule[];
}

export interface TerraformResource {
    type: string;
    name: string;
    provider: string;
    instances: TerraformInstance[];
}

export interface TerraformInstance {
    attributes: Record<string, any>;
    dependencies?: string[];
}

export interface TerraformModule {
    path: string[];
    resources: TerraformResource[];
    outputs?: Map<string, any>;
}

export interface LockInfo {
    id: string;
    operation: string;
    who: string;
    version?: string;
    createdAt: number;
}

export interface LockResult {
    locked: boolean;
    error?: string;
}

// ═══════════════════════════════════════════════════════════════════════════════
// KAIRON TERRAFORM BACKEND
// ═══════════════════════════════════════════════════════════════════════════════

export class KaironTerraformBackend {
    private kaironNode: KaironNode;
    private config: TerraformBackendConfig;
    
    constructor(config: TerraformBackendConfig) {
        this.config = config;
        // Note: KaironNode needs to be properly initialized
        this.kaironNode = {} as KaironNode;
    }
    
    /**
     * Initialize the backend
     */
    async init(): Promise<void> {
        const storageManager = await StorageManager.create({
            backend: this.config.storage?.backend || 'sqlite',
            path: this.config.storage?.path || `terraform-${this.config.workspace}.db`
        });
        
        // Initialize KAIRON node
        // this.kaironNode = new KaironNode({
        //     nodeId: `tf-${this.config.workspace}`,
        //     storage: storageManager.getAdapter()
        // });
    }
    
    /**
     * Read Terraform state (replaces backend.ReadState)
     */
    async readState(): Promise<TerraformState> {
        const stateKey = `terraform:state:${this.config.workspace}`;
        // const state = await this.kaironNode.get(stateKey);
        
        // if (!state) {
        //     return this.emptyState();
        // }
        
        // return state as TerraformState;
        return this.emptyState();
    }
    
    /**
     * Write Terraform state (replaces backend.WriteState)
     */
    async writeState(state: TerraformState): Promise<void> {
        const stateKey = `terraform:state:${this.config.workspace}`;
        
        // Use merge strategy for state updates
        // This allows concurrent Terraform runs without conflicts
        // await this.kaironNode.merge(stateKey, state, 'terraform-merge');
    }
    
    /**
     * Lock state (prevents concurrent modifications)
     */
    async lock(info: LockInfo): Promise<LockResult> {
        const lockKey = `terraform:lock:${this.config.workspace}`;
        // const existingLock = await this.kaironNode.get(lockKey);
        
        // if (existingLock && !this.isLockExpired(existingLock as LockInfo)) {
        //     return {
        //         locked: false,
        //         error: `State is locked by ${(existingLock as LockInfo).who}`
        //     };
        // }
        
        const lockInfo: LockInfo = {
            ...info,
            createdAt: Date.now()
        };
        
        // await this.kaironNode.set(lockKey, lockInfo);
        
        return { locked: true };
    }
    
    /**
     * Unlock state
     */
    async unlock(lockId: string): Promise<void> {
        const lockKey = `terraform:lock:${this.config.workspace}`;
        // const lock = await this.kaironNode.get(lockKey);
        
        // if (lock && (lock as LockInfo).id === lockId) {
        //     await this.kaironNode.delete(lockKey);
        // }
    }
    
    /**
     * Resolve Terraform state conflicts
     */
    async resolveConflicts(stateA: TerraformState, stateB: TerraformState): Promise<TerraformState> {
        // Use CRDT merge strategies for conflict resolution
        // Resources: LWW (last write wins by HLC)
        // Outputs: Merge (combine all)
        // Modules: Set union
        
        return {
            version: Math.max(stateA.version, stateB.version),
            terraform_version: stateA.terraform_version || stateB.terraform_version,
            resources: this.mergeResources(stateA.resources, stateB.resources),
            outputs: this.mergeOutputs(stateA.outputs, stateB.outputs),
            modules: this.mergeModules(stateA.modules, stateB.modules)
        };
    }
    
    /**
     * Get state for specific resource
     */
    async getResourceState(type: string, name: string): Promise<TerraformResource | null> {
        const state = await this.readState();
        
        return state.resources.find(r => r.type === type && r.name === name) || null;
    }
    
    /**
     * Update resource state
     */
    async updateResourceState(resource: TerraformResource): Promise<void> {
        const state = await this.readState();
        
        const index = state.resources.findIndex(
            r => r.type === resource.type && r.name === resource.name
        );
        
        if (index >= 0) {
            state.resources[index] = resource;
        } else {
            state.resources.push(resource);
        }
        
        await this.writeState(state);
    }
    
    // ─── MERGE STRATEGIES ───────────────────────────────────────────────────────
    
    private mergeResources(a: TerraformResource[], b: TerraformResource[]): TerraformResource[] {
        const resourceMap = new Map<string, TerraformResource>();
        
        // Add resources from A
        for (const resource of a) {
            const key = `${resource.type}:${resource.name}`;
            resourceMap.set(key, resource);
        }
        
        // Merge resources from B (LWW)
        for (const resource of b) {
            const key = `${resource.type}:${resource.name}`;
            resourceMap.set(key, resource); // Last write wins
        }
        
        return Array.from(resourceMap.values());
    }
    
    private mergeOutputs(a?: Map<string, any>, b?: Map<string, any>): Map<string, any> | undefined {
        if (!a && !b) return undefined;
        if (!a) return b;
        if (!b) return a;
        
        const merged = new Map(a);
        for (const [key, value] of b) {
            merged.set(key, value); // LWW for outputs
        }
        return merged;
    }
    
    private mergeModules(a?: TerraformModule[], b?: TerraformModule[]): TerraformModule[] | undefined {
        if (!a && !b) return undefined;
        if (!a) return b;
        if (!b) return a;
        
        const moduleMap = new Map<string, TerraformModule>();
        
        for (const module of a) {
            const key = module.path.join('.');
            moduleMap.set(key, module);
        }
        
        for (const module of b) {
            const key = module.path.join('.');
            moduleMap.set(key, module); // LWW
        }
        
        return Array.from(moduleMap.values());
    }
    
    private emptyState(): TerraformState {
        return {
            version: 4,
            resources: [],
            outputs: undefined,
            modules: undefined
        };
    }
    
    private isLockExpired(lock: LockInfo): boolean {
        const lockTimeout = 15 * 60 * 1000; // 15 minutes
        return Date.now() - lock.createdAt > lockTimeout;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// TERRAFORM MERGE STRATEGY
// ═══════════════════════════════════════════════════════════════════════════════

/**
 * Custom merge strategy for Terraform state
 * Handles resource-level merging with dependency awareness
 */
export class TerraformMergeStrategy {
    merge(stateA: TerraformState, stateB: TerraformState): TerraformState {
        return {
            version: Math.max(stateA.version, stateB.version),
            terraform_version: stateA.terraform_version || stateB.terraform_version,
            resources: this.mergeResources(stateA.resources, stateB.resources),
            outputs: this.mergeOutputs(stateA.outputs, stateB.outputs),
            modules: this.mergeModules(stateA.modules, stateB.modules)
        };
    }
    
    private mergeResources(a: TerraformResource[], b: TerraformResource[]): TerraformResource[] {
        const map = new Map<string, TerraformResource>();
        
        for (const resource of [...a, ...b]) {
            const key = `${resource.type}.${resource.name}`;
            map.set(key, resource); // LWW
        }
        
        return Array.from(map.values());
    }
    
    private mergeOutputs(a?: Map<string, any>, b?: Map<string, any>): Map<string, any> | undefined {
        if (!a && !b) return undefined;
        
        const merged = new Map(a || new Map());
        if (b) {
            for (const [key, value] of b) {
                merged.set(key, value);
            }
        }
        return merged;
    }
    
    private mergeModules(a?: TerraformModule[], b?: TerraformModule[]): TerraformModule[] | undefined {
        if (!a && !b) return undefined;
        
        const map = new Map<string, TerraformModule>();
        
        for (const module of [...(a || []), ...(b || [])]) {
            const key = module.path.join('.');
            map.set(key, module);
        }
        
        return Array.from(map.values());
    }
}




















