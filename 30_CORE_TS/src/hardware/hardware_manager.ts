/**
 * KAIRON Core - Hardware Manager
 * Unified hardware acceleration and optimization
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * Integrates GPU, CPU, and IO optimizations for NVIDIA acquisition
 */

import { GPUAccelerator, GPUConfig } from './gpu_accelerator';
import { CPUOptimizer, CPUConfig } from './cpu_optimizer';
import { IOOptimizer, IOConfig } from './io_optimizer';
import { AVEGBridge, AVEGConfig } from '../aveg';
import { AxiomBridge } from '../axiom';
import { State, HLC, CausalOperation } from '../types';

export interface HardwareConfig {
    gpu?: GPUConfig;
    cpu?: CPUConfig;
    io?: IOConfig;
    aveg?: AVEGConfig;
    axiom?: { enabled: boolean };
    autoDetect?: boolean;
    preferGPU?: boolean;
    preferAVEG?: boolean;
}

/**
 * Hardware Manager
 * Unified interface for GPU, CPU, and IO optimizations
 */
export class HardwareManager {
    private gpu: GPUAccelerator | null = null;
    private cpu: CPUOptimizer;
    private io: IOOptimizer;
    private aveg: AVEGBridge | null = null;
    private axiom: AxiomBridge | null = null;
    private config: HardwareConfig;

    constructor(config: HardwareConfig = {}) {
        this.config = {
            autoDetect: config.autoDetect !== false,
            preferGPU: config.preferGPU !== false,
            ...config,
        };

        // Initialize CPU optimizer (always available)
        this.cpu = new CPUOptimizer(config.cpu);

        // Initialize IO optimizer (always available)
        this.io = new IOOptimizer(config.io);

        // Initialize GPU if enabled
        if (config.gpu?.enabled !== false) {
            this.gpu = new GPUAccelerator(config.gpu || { enabled: true });
        }

        // Initialize AVEG if enabled
        if (config.aveg?.enabled !== false) {
            this.aveg = new AVEGBridge(config.aveg || { enabled: true });
        }

        // Initialize AXIOM if enabled
        if (config.axiom?.enabled !== false) {
            this.axiom = new AxiomBridge();
        }
    }

    /**
     * Initialize hardware accelerators
     */
    async initialize(): Promise<void> {
        // Initialize GPU if available
        if (this.gpu) {
            await this.gpu.initialize();
        }

        // Initialize AVEG if available
        if (this.aveg) {
            await this.aveg.initialize();
        }

        // CPU is always ready
        // IO is always ready
    }

    /**
     * Optimized operation processing
     * Automatically selects best hardware (GPU > CPU)
     */
    async processOperations(operations: CausalOperation[], state: State, clock: HLC): Promise<State> {
        // Prefer GPU if available
        if (this.gpu && this.config.preferGPU) {
            try {
                return await this.gpu.batchApplyOperations({
                    operations,
                    state,
                    clock,
                });
            } catch (error) {
                // Fallback to CPU
                console.warn('GPU processing failed, falling back to CPU', error);
            }
        }

        // Use CPU optimizer
        const optimizedOps = await this.cpu.parallelProcessOperations(operations);
        return await this.cpu.simdMerge(state, this.operationsToState(optimizedOps));
    }

    /**
     * Optimized state query
     */
    async queryState(state: State, filter: (key: string, value: any) => boolean): Promise<State> {
        // Use GPU if available for large states
        if (this.gpu && Object.keys(state).length > 10000) {
            return await this.gpu.gpuQuery(state, filter);
        }

        // Use CPU for smaller states
        const keys = Object.keys(state);
        const values = await this.cpu.cacheOptimizedAccess(state, keys);

        const result: State = {};
        for (let i = 0; i < keys.length; i++) {
            if (filter(keys[i], values[i])) {
                result[keys[i]] = values[i];
            }
        }

        return result;
    }

    /**
     * Optimized conflict resolution
     */
    async resolveConflicts(operations: CausalOperation[]): Promise<CausalOperation[]> {
        // Use GPU for large batches
        if (this.gpu && operations.length > 1000) {
            return await this.gpu.gpuResolveConflicts(operations);
        }

        // Use CPU for smaller batches
        const batches = await this.cpu.parallelConflictDetection(operations);
        return batches.flat();
    }

    /**
     * Optimized I/O operations
     */
    async writeOperations(operations: CausalOperation[]): Promise<void> {
        for (const op of operations) {
            await this.io.batchedWrite(op);
        }
        await this.io.flushWriteQueue();
    }

    async readOperations(keys: string[]): Promise<Map<string, CausalOperation>> {
        return await this.io.batchedRead(keys) as Map<string, CausalOperation>;
    }

    /**
     * Get hardware capabilities
     */
    getCapabilities(): {
        gpu: boolean;
        cuda: boolean;
        tensorRT: boolean;
        rapids: boolean;
        simd: boolean;
        multiThreading: boolean;
        nvme: boolean;
        rdma: boolean;
        aveg: boolean;
        ioUring: boolean;
        zeroCopy: boolean;
        axiom: boolean;
    } {
        return {
            gpu: this.gpu !== null,
            cuda: this.gpu !== null,
            tensorRT: this.config.gpu?.useTensorRT || false,
            rapids: this.config.gpu?.useRAPIDS || false,
            simd: this.config.cpu?.useSIMD !== false,
            multiThreading: this.config.cpu?.useWorkerThreads !== false,
            nvme: this.config.io?.useNVMe !== false,
            rdma: this.config.io?.useRDMA || false,
            aveg: this.aveg !== null && this.aveg.isAvailable(),
            ioUring: this.aveg !== null,
            zeroCopy: this.aveg !== null,
            axiom: this.axiom !== null,
        };
    }

    /**
     * Get the AXIOM bridge instance
     */
    getAxiom(): AxiomBridge | null {
        return this.axiom;
    }

    /**
     * Get performance metrics
     */
    async getPerformanceMetrics(): Promise<{
        gpuMemory?: { total: number; used: number; free: number };
        cpuInfo: { cores: number; threads: number };
        avegMetrics?: {
            arenaUsedBytes: number;
            arenaFreeBytes: number;
            transportLatencyNs: bigint;
            hlcDriftNs: bigint;
        };
        axiomStats?: {
            cacheSize: number;
            isWasm: boolean;
        };
    }> {
        const metrics: any = {
            cpuInfo: this.cpu.getCPUInfo(),
            ioStats: this.io.getIOStats(),
        };

        if (this.gpu) {
            metrics.gpuMemory = await this.gpu.getGPUMemoryUsage();
        }

        if (this.aveg && this.aveg.isAvailable()) {
            metrics.avegMetrics = this.aveg.getMetrics();
        }

        if (this.axiom) {
            metrics.axiomStats = this.axiom.getStats();
        }

        return metrics;
    }

    // Private helpers

    private operationsToState(operations: CausalOperation[]): State {
        const state: State = {};
        for (const op of operations) {
            if (op.type !== 'delete') {
                state[op.key] = op.payload;
            }
        }
        return state;
    }
}




















