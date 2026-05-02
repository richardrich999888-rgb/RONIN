/**
 * KAIRON Core - AVEG Bridge
 * Integration layer for AVEG kernel-bypass runtime
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { AVEGArena, ArenaConfig } from './aveg_arena';
import { AVEGTransport, TransportConfig } from './aveg_transport';
import { AVEGHLC, HLCConfig } from './aveg_hlc';
import { AVEGSecurity, SecurityConfig } from './aveg_security';

export interface AVEGConfig {
    arena?: ArenaConfig;
    transport?: TransportConfig;
    hlc?: HLCConfig;
    security?: SecurityConfig;
    enabled?: boolean;
}

/**
 * AVEG Bridge
 * Unified interface to AVEG kernel-bypass runtime
 */
export class AVEGBridge {
    private arena: AVEGArena;
    private transport: AVEGTransport;
    private hlc: AVEGHLC;
    private security: AVEGSecurity;
    private config: AVEGConfig;
    private initialized = false;

    constructor(config: AVEGConfig = {}) {
        this.config = {
            enabled: config.enabled !== false,
            ...config,
        };

        this.arena = new AVEGArena(config.arena);
        this.transport = new AVEGTransport(config.transport);
        this.hlc = new AVEGHLC(config.hlc);
        this.security = new AVEGSecurity(config.security);
    }

    /**
     * Initialize all AVEG subsystems
     */
    async initialize(): Promise<void> {
        if (this.initialized) return;

        await this.arena.initialize();
        await this.transport.initialize();
        await this.hlc.initialize();
        await this.security.initialize();

        this.initialized = true;
    }

    /**
     * Check if AVEG is available and initialized
     */
    isAvailable(): boolean {
        return this.config.enabled === true && this.initialized;
    }

    /**
     * Get the zero-copy memory arena
     */
    getArena(): AVEGArena {
        return this.arena;
    }

    /**
     * Get the kernel-bypass transport
     */
    getTransport(): AVEGTransport {
        return this.transport;
    }

    /**
     * Get the hardware-accelerated HLC
     */
    getHLC(): AVEGHLC {
        return this.hlc;
    }

    /**
     * Get the hardware-bound security layer
     */
    getSecurity(): AVEGSecurity {
        return this.security;
    }

    /**
     * Allocate zero-copy buffer for CRDT state. Throws if not initialized.
     */
    allocate(size: number): Uint8Array {
        if (!this.initialized) {
            throw new Error('AVEG not initialized');
        }
        return this.arena.allocate(size);
    }

    /**
     * Generate a hardware-accelerated HLC timestamp. Throws if not initialized.
     */
    now(nodeId: string): { wallTime: bigint; logical: number; nodeId: string } {
        if (!this.initialized) throw new Error('AVEG not initialized');
        return this.hlc.now(nodeId);
    }

    /**
     * Send data via kernel-bypass transport. Throws if not initialized.
     */
    async send(target: string, data: Uint8Array): Promise<void> {
        if (!this.initialized) throw new Error('AVEG not initialized');
        return this.transport.send(target, data);
    }

    /**
     * Sign data with hardware-bound key. Throws if not initialized.
     */
    sign(data: Uint8Array): Uint8Array {
        if (!this.initialized) throw new Error('AVEG not initialized');
        return this.security.sign(data);
    }

    /**
     * Get performance metrics. Returns zeros if not initialized.
     */
    getMetrics(): {
        arenaUsedBytes: number;
        arenaFreeBytes: number;
        transportLatencyNs: bigint;
        hlcDriftNs: bigint;
    } {
        if (!this.initialized) {
            return {
                arenaUsedBytes: 0,
                arenaFreeBytes: 0,
                transportLatencyNs: BigInt(0),
                hlcDriftNs: BigInt(0),
            };
        }
        return {
            arenaUsedBytes: this.arena.getUsedBytes(),
            arenaFreeBytes: this.arena.getFreeBytes(),
            transportLatencyNs: this.transport.getLatencyNs(),
            hlcDriftNs: this.hlc.getDriftNs(),
        };
    }

    /**
     * Shutdown AVEG subsystems. Idempotent; order: transport first, then arena reset.
     */
    async shutdown(): Promise<void> {
        if (!this.initialized) return;
        await this.transport.shutdown();
        this.arena.reset();
        this.initialized = false;
    }
}
