/**
 * KAIRON - ProprietaryWireProtocol Tests
 * Comprehensive tests for custom binary protocol
 */

import { ProprietaryWireProtocol, MessageType, ProtocolError } from '../../src/protocol/ProprietaryWireProtocol';

describe('ProprietaryWireProtocol', () => {
    describe('encode/decode', () => {
        it('should encode and decode sync request', () => {
            const payload = {
                operations: [{ id: 'op1', type: 'set', key: 'test', value: 123 }],
                fromNode: 'node1',
                toNode: 'node2'
            };

            const encoded = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, payload, false);
            const decoded = ProprietaryWireProtocol.decode(encoded);

            expect(decoded.header.messageType).toBe(MessageType.SYNC_REQUEST);
            expect(decoded.payload).toEqual(payload);
        });

        it('should encode and decode with encryption', () => {
            const payload = { secret: 'sensitive data', value: 42 };

            const encoded = ProprietaryWireProtocol.encode(MessageType.OPERATION_BROADCAST, payload, true);
            const decoded = ProprietaryWireProtocol.decode(encoded);

            expect(decoded.header.encrypted).toBe(true);
            expect(decoded.payload).toEqual(payload);
        });

        it('should include correct magic number', () => {
            const encoded = ProprietaryWireProtocol.encode(MessageType.HEARTBEAT, {}, false);
            const decoded = ProprietaryWireProtocol.decode(encoded);

            expect(decoded.header.magic).toBe((ProprietaryWireProtocol as any).MAGIC_NUMBER);
        });

        it('should include timestamp in header', () => {
            const before = Date.now();
            const encoded = ProprietaryWireProtocol.encode(MessageType.HEARTBEAT, {});
            const decoded = ProprietaryWireProtocol.decode(encoded);
            const after = Date.now();

            expect(decoded.header.timestamp).toBeGreaterThanOrEqual(before);
            expect(decoded.header.timestamp).toBeLessThanOrEqual(after);
        });

        it('should reject invalid magic number', () => {
            const encoded = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, {});

            // Corrupt magic number
            encoded.writeUInt32BE(0xDEADBEEF, 4);

            expect(() => ProprietaryWireProtocol.decode(encoded)).toThrow(ProtocolError);
            expect(() => ProprietaryWireProtocol.decode(encoded)).toThrow('Invalid magic number');
        });

        it('should reject unsupported protocol version', () => {
            const encoded = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, {});

            // Set invalid version
            encoded.writeUInt32BE(999, 0);

            expect(() => ProprietaryWireProtocol.decode(encoded)).toThrow(ProtocolError);
            expect(() => ProprietaryWireProtocol.decode(encoded)).toThrow('Unsupported protocol version');
        });

        it('should detect checksum corruption', () => {
            const encoded = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, { data: 'test' });

            // Corrupt payload (after header)
            encoded[32] = encoded[32] ^ 0xFF;

            expect(() => ProprietaryWireProtocol.decode(encoded)).toThrow(ProtocolError);
            expect(() => ProprietaryWireProtocol.decode(encoded)).toThrow('Checksum mismatch');
        });
    });

    describe('handshake', () => {
        it('should create handshake message', () => {
            const nodeId = 'node-123';
            const handshake = ProprietaryWireProtocol.createHandshake(nodeId);

            expect(handshake).toBeInstanceOf(Buffer);
            expect(handshake.length).toBeGreaterThan(32); // Header + payload
        });

        it('should include node capabilities in handshake', () => {
            const nodeId = 'node-123';
            const handshake = ProprietaryWireProtocol.createHandshake(nodeId);
            const decoded = ProprietaryWireProtocol.decode(handshake);

            expect(decoded.payload.nodeId).toBe(nodeId);
            expect(decoded.payload.capabilities).toContain('sync');
            expect(decoded.payload.capabilities).toContain('crdt');
            expect(decoded.payload.capabilities).toContain('gpu');
            expect(decoded.payload.capabilities).toContain('quantum');
        });

        it('should verify valid handshake response', () => {
            const handshake = ProprietaryWireProtocol.createHandshake('node1');
            const decoded = ProprietaryWireProtocol.decode(handshake);
            const challenge = decoded.payload.challenge;

            // Create proper response
            const crypto = require('crypto');
            const response = crypto
                .createHash('sha256')
                .update(challenge + (ProprietaryWireProtocol as any).encryptionKey.toString('hex'))
                .digest('hex');

            const responseMessage = ProprietaryWireProtocol.encode(MessageType.HANDSHAKE, {
                response
            }, true);

            const valid = ProprietaryWireProtocol.verifyHandshake(responseMessage, challenge);

            expect(valid).toBe(true);
        });

        it('should reject invalid handshake response', () => {
            const handshake = ProprietaryWireProtocol.createHandshake('node1');
            const decoded = ProprietaryWireProtocol.decode(handshake);
            const challenge = decoded.payload.challenge;

            const responseMessage = ProprietaryWireProtocol.encode(MessageType.HANDSHAKE, {
                response: 'wrong-response'
            }, true);

            const valid = ProprietaryWireProtocol.verifyHandshake(responseMessage, challenge);

            expect(valid).toBe(false);
        });
    });

    describe('encryption', () => {
        it('should encrypt payloads when requested', () => {
            const payload = { secret: 'very sensitive' };

            const unencrypted = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, payload, false);
            const encrypted = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, payload, true);

            // Encrypted should be different binary
            expect(encrypted.equals(unencrypted)).toBe(false);

            // But both should decode to same payload
            const decoded1 = ProprietaryWireProtocol.decode(unencrypted);
            const decoded2 = ProprietaryWireProtocol.decode(encrypted);

            expect(decoded1.payload).toEqual(decoded2.payload);
        });

        it('should use different IV for each encryption', () => {
            const payload = { data: 'test' };

            const encrypted1 = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, payload, true);
            const encrypted2 = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, payload, true);

            // Different IVs mean different ciphertext
            expect(encrypted1.equals(encrypted2)).toBe(false);
        });
    });

    describe('message types', () => {
        it('should support all message types', () => {
            const messageTypes = [
                MessageType.SYNC_REQUEST,
                MessageType.SYNC_RESPONSE,
                MessageType.OPERATION_BROADCAST,
                MessageType.HEARTBEAT,
                MessageType.HANDSHAKE,
                MessageType.ENCRYPTED_PAYLOAD
            ];

            for (const type of messageTypes) {
                const encoded = ProprietaryWireProtocol.encode(type, { test: true }, false);
                const decoded = ProprietaryWireProtocol.decode(encoded);

                expect(decoded.header.messageType).toBe(type);
            }
        });
    });

    describe('binary format', () => {
        it('should create fixed-size header', () => {
            const small = ProprietaryWireProtocol.encode(MessageType.HEARTBEAT, {});
            const large = ProprietaryWireProtocol.encode(MessageType.SYNC_REQUEST, { data: 'x'.repeat(10000) });

            // Both should have 32-byte header
            expect(small.length).toBeGreaterThanOrEqual(32);
            expect(large.length).toBeGreaterThanOrEqual(32);
        });

        it('should handle empty payloads', () => {
            const encoded = ProprietaryWireProtocol.encode(MessageType.HEARTBEAT, {});
            const decoded = ProprietaryWireProtocol.decode(encoded);

            expect(decoded.payload).toEqual({});
        });

        it('should handle large payloads', () => {
            const largePayload = {
                data: 'x'.repeat(100000),
                array: Array(1000).fill({ value: 123 })
            };

            const encoded = ProprietaryWireProtocol.encode(MessageType.OPERATION_BROADCAST, largePayload);
            const decoded = ProprietaryWireProtocol.decode(encoded);

            expect(decoded.payload).toEqual(largePayload);
        });
    });
});
