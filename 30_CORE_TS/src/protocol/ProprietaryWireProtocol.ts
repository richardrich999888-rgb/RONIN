/**
 * KAIRON - Proprietary Wire Protocol (KWP)
 * Non-standard network protocol to prevent interoperability
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * PATENT PENDING - Proprietary binary protocol
 */

import * as crypto from 'crypto';
import CodeObfuscator from '../protection/CodeObfuscator';

export interface KWPHeader {
    version: number;
    magic: number; // Magic number to identify KAIRON protocol
    messageType: MessageType;
    timestamp: number;
    checksum: string;
    encrypted: boolean;
}

export enum MessageType {
    SYNC_REQUEST = 0x01,
    SYNC_RESPONSE = 0x02,
    OPERATION_BROADCAST = 0x03,
    HEARTBEAT = 0x04,
    HANDSHAKE = 0x05,
    ENCRYPTED_PAYLOAD = 0xFF
}

/**
 * Proprietary wire protocol to prevent forking and interoperability
 * Uses custom binary format that only KAIRON can parse
 */
export class ProprietaryWireProtocol {
    private static readonly MAGIC_NUMBER = 0xCA1A0B; // Proprietary identifier
    private static readonly PROTOCOL_VERSION = 1;
    private static encryptionKey: Buffer;

    static {
        // Initialize encryption key from obfuscated constant
        const seed = CodeObfuscator.deobfuscateString(
            CodeObfuscator.obfuscateString('kairon-wire-protocol-2025')
        );
        ProprietaryWireProtocol.encryptionKey = crypto.scryptSync(seed, 'salt', 32);
    }

    /**
     * Encode message to proprietary binary format
     * Format: [Header:32bytes][Payload:variable]
     */
    static encode(messageType: MessageType, payload: any, encrypt: boolean = true): Buffer {
        const payloadBuffer = Buffer.from(JSON.stringify(payload), 'utf8');

        // Optionally encrypt payload
        const finalPayload = encrypt
            ? this.encryptPayload(payloadBuffer)
            : payloadBuffer;

        // Create header
        const header: KWPHeader = {
            version: this.PROTOCOL_VERSION,
            magic: this.MAGIC_NUMBER,
            messageType: encrypt ? MessageType.ENCRYPTED_PAYLOAD : messageType,
            timestamp: Date.now(),
            checksum: this.calculateChecksum(finalPayload),
            encrypted: encrypt
        };

        // Serialize header (32 bytes)
        const headerBuffer = this.serializeHeader(header);

        // Combine header + payload
        return Buffer.concat([headerBuffer, finalPayload]);
    }

    /**
     * Decode message from proprietary binary format
     */
    static decode(buffer: Buffer): { header: KWPHeader; payload: any } {
        // Extract header (first 32 bytes)
        const headerBuffer = buffer.slice(0, 32);
        const header = this.deserializeHeader(headerBuffer);

        // Verify magic number (prevent non-KAIRON clients)
        if (header.magic !== this.MAGIC_NUMBER) {
            throw new ProtocolError('Invalid magic number - not a KAIRON protocol message');
        }

        // Verify version
        if (header.version !== this.PROTOCOL_VERSION) {
            throw new ProtocolError(`Unsupported protocol version: ${header.version}`);
        }

        // Extract payload
        const payloadBuffer = buffer.slice(32);

        // Verify checksum
        const actualChecksum = this.calculateChecksum(payloadBuffer);
        if (actualChecksum.substring(0, 28) !== header.checksum) {
            throw new ProtocolError('Checksum mismatch - corrupted or tampered message');
        }

        // Decrypt if necessary
        const finalPayload = header.encrypted
            ? this.decryptPayload(payloadBuffer)
            : payloadBuffer;

        // Parse payload
        const payload = JSON.parse(finalPayload.toString('utf8'));

        return { header, payload };
    }

    /**
     * Create handshake message with challenge-response
     */
    static createHandshake(nodeId: string): Buffer {
        const challenge = crypto.randomBytes(32).toString('hex');

        return this.encode(MessageType.HANDSHAKE, {
            nodeId,
            challenge,
            protocolVersion: this.PROTOCOL_VERSION,
            capabilities: ['sync', 'crdt', 'gpu', 'quantum']
        }, true);
    }

    /**
     * Verify handshake response
     */
    static verifyHandshake(responseBuffer: Buffer, expectedChallenge: string): boolean {
        try {
            const { header, payload } = this.decode(responseBuffer);

            if (header.messageType !== MessageType.HANDSHAKE && header.messageType !== MessageType.ENCRYPTED_PAYLOAD) {
                return false;
            }

            // Verify challenge-response
            const expectedResponse = crypto
                .createHash('sha256')
                .update(expectedChallenge + this.encryptionKey.toString('hex'))
                .digest('hex');

            return payload.response === expectedResponse;
        } catch {
            return false;
        }
    }

    // Private helper methods

    private static serializeHeader(header: KWPHeader): Buffer {
        const buffer = Buffer.alloc(32);

        buffer.writeUInt32BE(header.version, 0);
        buffer.writeUInt32BE(header.magic, 4);
        buffer.writeUInt8(header.messageType, 8);
        buffer.writeBigUInt64BE(BigInt(header.timestamp), 9);
        buffer.write(header.checksum.substring(0, 28), 17, 'hex'); // 14 bytes for checksum
        buffer.writeUInt8(header.encrypted ? 1 : 0, 31);

        return buffer;
    }

    private static deserializeHeader(buffer: Buffer): KWPHeader {
        return {
            version: buffer.readUInt32BE(0),
            magic: buffer.readUInt32BE(4),
            messageType: buffer.readUInt8(8),
            timestamp: Number(buffer.readBigUInt64BE(9)),
            checksum: buffer.slice(17, 31).toString('hex'),
            encrypted: buffer.readUInt8(31) === 1
        };
    }

    private static calculateChecksum(data: Buffer): string {
        return crypto.createHash('sha256').update(data).digest('hex');
    }

    private static encryptPayload(payload: Buffer): Buffer {
        const iv = crypto.randomBytes(16);
        const cipher = crypto.createCipheriv('aes-256-cbc', this.encryptionKey, iv);

        const encrypted = Buffer.concat([
            cipher.update(payload),
            cipher.final()
        ]);

        // Prepend IV to encrypted data
        return Buffer.concat([iv, encrypted]);
    }

    private static decryptPayload(encryptedPayload: Buffer): Buffer {
        // Extract IV (first 16 bytes)
        const iv = encryptedPayload.slice(0, 16);
        const encrypted = encryptedPayload.slice(16);

        const decipher = crypto.createDecipheriv('aes-256-cbc', this.encryptionKey, iv);

        return Buffer.concat([
            decipher.update(encrypted),
            decipher.final()
        ]);
    }
}

export class ProtocolError extends Error {
    constructor(message: string) {
        super(message);
        this.name = 'ProtocolError';
    }
}

/**
 * Protocol version negotiation
 */
export class ProtocolNegotiator {
    private static supportedVersions = [1];

    static negotiate(clientVersions: number[]): number | null {
        // Find highest common version
        const common = clientVersions.filter(v => this.supportedVersions.includes(v));

        if (common.length === 0) {
            return null;
        }

        return Math.max(...common);
    }

    static isCompatible(version: number): boolean {
        return this.supportedVersions.includes(version);
    }
}

export default ProprietaryWireProtocol;
