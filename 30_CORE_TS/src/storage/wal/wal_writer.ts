/**
 * KAIRON - Write-Ahead Log Writer
 * Crash-consistent durability for operations
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import * as fs from 'fs';
import * as path from 'path';
import { createHash } from 'crypto';
import { CausalOperation } from '../../types';
import { BinaryCodec } from '../../runtime/binary_codec';

/**
 * WAL Entry Header
 */
export interface WALEntryHeader {
    sequence: bigint;
    timestamp: number;
    payloadLength: number;
    checksum: string;
}

/**
 * WAL Entry
 */
export interface WALEntry {
    header: WALEntryHeader;
    operation: CausalOperation;
}

/**
 * Fsync Policy
 */
export type FsyncPolicy = 'none' | 'batch' | 'every' | 'periodic';

/**
 * WAL Configuration
 */
export interface WALConfig {
    directory: string;
    maxSegmentSize: number; // bytes
    fsyncPolicy: FsyncPolicy;
    fsyncIntervalMs: number;
    rotationThreshold: number; // number of entries
}

const DEFAULT_CONFIG: WALConfig = {
    directory: './wal',
    maxSegmentSize: 64 * 1024 * 1024, // 64MB
    fsyncPolicy: 'batch',
    fsyncIntervalMs: 100,
    rotationThreshold: 10000
};

/**
 * WAL Writer
 * 
 * Provides:
 * - Sequential append-only log
 * - Configurable fsync policies
 * - Automatic segment rotation
 * - Checksum validation
 */
export class WALWriter {
    private config: WALConfig;
    private codec: BinaryCodec;
    private currentSegment: number = 0;
    private currentSequence: bigint = 0n;
    private fd: number | null = null;
    private pendingOps: WALEntry[] = [];
    private fsyncTimer: NodeJS.Timeout | null = null;

    constructor(config: Partial<WALConfig> = {}) {
        this.config = { ...DEFAULT_CONFIG, ...config };
        this.codec = new BinaryCodec();
    }

    /**
     * Initialize the WAL
     */
    async init(): Promise<void> {
        if (!fs.existsSync(this.config.directory)) {
            fs.mkdirSync(this.config.directory, { recursive: true });
        }

        // Find the latest segment
        const segments = fs.readdirSync(this.config.directory)
            .filter(f => f.startsWith('wal_') && f.endsWith('.log'))
            .sort();

        if (segments.length > 0) {
            this.currentSegment = parseInt(segments[segments.length - 1].split('_')[1], 10);
        }

        this.openSegment();

        // Start fsync timer if using periodic policy
        if (this.config.fsyncPolicy === 'periodic') {
            this.fsyncTimer = setInterval(() => this.fsync(), this.config.fsyncIntervalMs);
        }
    }

    /**
     * Append an operation to the WAL
     */
    async append(operation: CausalOperation): Promise<bigint> {
        const sequence = this.currentSequence++;
        const binary = this.codec.encodeOperation(operation);
        const checksum = createHash('sha256').update(binary).digest('hex').substring(0, 16);

        const header: WALEntryHeader = {
            sequence,
            timestamp: Date.now(),
            payloadLength: binary.length,
            checksum
        };

        const entry: WALEntry = { header, operation };

        // Write header
        const headerBuf = this.serializeHeader(header);
        fs.writeSync(this.fd!, headerBuf);

        // Write payload
        fs.writeSync(this.fd!, binary);

        // Handle fsync based on policy
        switch (this.config.fsyncPolicy) {
            case 'every':
                this.fsync();
                break;
            case 'batch':
                this.pendingOps.push(entry);
                if (this.pendingOps.length >= 100) {
                    this.fsync();
                    this.pendingOps = [];
                }
                break;
        }

        // Check for rotation
        const stats = fs.fstatSync(this.fd!);
        if (stats.size >= this.config.maxSegmentSize) {
            this.rotateSegment();
        }

        return sequence;
    }

    /**
     * Force fsync to disk
     */
    fsync(): void {
        if (this.fd !== null) {
            fs.fsyncSync(this.fd);
        }
    }

    /**
     * Get current sequence number
     */
    getCurrentSequence(): bigint {
        return this.currentSequence;
    }

    /**
     * Close the WAL
     */
    close(): void {
        if (this.fsyncTimer) {
            clearInterval(this.fsyncTimer);
        }
        this.fsync();
        if (this.fd !== null) {
            fs.closeSync(this.fd);
            this.fd = null;
        }
    }

    // Private methods

    private openSegment(): void {
        const segmentPath = path.join(
            this.config.directory,
            `wal_${String(this.currentSegment).padStart(8, '0')}.log`
        );
        this.fd = fs.openSync(segmentPath, 'a');
    }

    private rotateSegment(): void {
        this.fsync();
        fs.closeSync(this.fd!);
        this.currentSegment++;
        this.openSegment();
    }

    private serializeHeader(header: WALEntryHeader): Buffer {
        const buf = Buffer.alloc(40);
        buf.writeBigUInt64BE(header.sequence, 0);
        buf.writeBigUInt64BE(BigInt(header.timestamp), 8);
        buf.writeUInt32BE(header.payloadLength, 16);
        buf.write(header.checksum, 20, 16, 'hex');
        return buf;
    }
}

/**
 * WAL Reader
 * 
 * Reads and replays operations from WAL segments
 */
export class WALReader {
    private config: WALConfig;
    private codec: BinaryCodec;

    constructor(config: Partial<WALConfig> = {}) {
        this.config = { ...DEFAULT_CONFIG, ...config };
        this.codec = new BinaryCodec();
    }

    /**
     * Read all entries from all segments
     */
    async readAll(): Promise<WALEntry[]> {
        const entries: WALEntry[] = [];

        if (!fs.existsSync(this.config.directory)) {
            return entries;
        }

        const segments = fs.readdirSync(this.config.directory)
            .filter(f => f.startsWith('wal_') && f.endsWith('.log'))
            .sort();

        for (const segment of segments) {
            const segmentEntries = await this.readSegment(path.join(this.config.directory, segment));
            entries.push(...segmentEntries);
        }

        return entries;
    }

    /**
     * Read entries from a single segment
     */
    private async readSegment(segmentPath: string): Promise<WALEntry[]> {
        const entries: WALEntry[] = [];
        const fd = fs.openSync(segmentPath, 'r');
        const stats = fs.fstatSync(fd);
        let offset = 0;

        while (offset < stats.size) {
            // Read header
            const headerBuf = Buffer.alloc(40);
            const headerBytesRead = fs.readSync(fd, headerBuf, 0, 40, offset);
            if (headerBytesRead < 40) break;

            const header: WALEntryHeader = {
                sequence: headerBuf.readBigUInt64BE(0),
                timestamp: Number(headerBuf.readBigUInt64BE(8)),
                payloadLength: headerBuf.readUInt32BE(16),
                checksum: headerBuf.toString('hex', 20, 28)
            };

            offset += 40;

            // Read payload
            const payloadBuf = Buffer.alloc(header.payloadLength);
            const payloadBytesRead = fs.readSync(fd, payloadBuf, 0, header.payloadLength, offset);
            if (payloadBytesRead < header.payloadLength) break;

            // Verify checksum
            const computedChecksum = createHash('sha256').update(payloadBuf).digest('hex').substring(0, 16);
            if (computedChecksum !== header.checksum) {
                console.error(`[WAL] Checksum mismatch at sequence ${header.sequence}`);
                break; // Stop reading on corruption
            }

            // Decode operation (simplified - would use binary decoding)
            // For now, we store as JSON fallback
            try {
                const operation = JSON.parse(payloadBuf.toString()) as CausalOperation;
                entries.push({ header, operation });
            } catch {
                // Skip malformed entries
            }

            offset += header.payloadLength;
        }

        fs.closeSync(fd);
        return entries;
    }
}
