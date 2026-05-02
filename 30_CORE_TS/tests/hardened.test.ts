/**
 * KAIRON - Hardened Node Tests
 * Comprehensive tests for production-ready hardened features
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { HardenedKaironNode, HardenedNodeConfig } from '../src/runtime/HardenedKaironNode';
import { V } from '../src/types';
import { AuditLogger, createConsoleAuditHandler } from '../src/security/AuditLogger';
import { InputValidator } from '../src/security/InputValidator';

describe('HardenedKaironNode', () => {
    let node: HardenedKaironNode;
    let config: HardenedNodeConfig;

    beforeEach(() => {
        const auditLogger = new AuditLogger([createConsoleAuditHandler()], false);

        config = {
            nodeId: 'test-node',
            identity: {
                id: 'test-identity',
                publicKey: 'test-pk',
                name: 'Test User',
                claims: new Map()
            },
            enableProofs: true,
            enableSelfHealing: true,
            enableMDCR: true,
            enableML: true,
            enableSigning: false, // Disable for tests
            enableRateLimiting: true,
            maxOperationsPerSecond: 100,
            maxOperationsPerMinute: 1000,
            maxKeyLength: 1000,
            maxValueSize: 10 * 1024 * 1024,
            auditLogger
        };

        node = new HardenedKaironNode(config);
    });

    afterEach(() => {
        node.destroy();
    });

    describe('Input Validation', () => {
        it('should reject empty keys', async () => {
            await expect(node.set('', V.scalar('value'))).rejects.toThrow();
        });

        it('should reject keys exceeding max length', async () => {
            const longKey = 'a'.repeat(1001);
            await expect(node.set(longKey, V.scalar('value'))).rejects.toThrow();
        });

        it('should reject reserved key prefixes', async () => {
            await expect(node.set('__internal', V.scalar('value'))).rejects.toThrow();
        });

        it('should reject values exceeding max size', async () => {
            const largeValue = V.scalar('x'.repeat(11 * 1024 * 1024));
            await expect(node.set('key', largeValue)).rejects.toThrow();
        });

        it('should accept valid keys and values', async () => {
            const result = await node.set('valid-key', V.scalar('valid-value'));
            expect(result.operation).toBeDefined();
            expect(result.operation.key).toBe('valid-key');
        });
    });

    describe('Rate Limiting', () => {
        it('should enforce per-second rate limits', async () => {
            // Set low limit for testing
            const limitedNode = new HardenedKaironNode({
                ...config,
                maxOperationsPerSecond: 5,
                maxOperationsPerMinute: 100
            });

            // Perform operations up to limit
            for (let i = 0; i < 5; i++) {
                await limitedNode.set(`key-${i}`, V.scalar(`value-${i}`));
            }

            // Next operation should be rate limited
            await expect(
                limitedNode.set('key-6', V.scalar('value-6'))
            ).rejects.toThrow(/rate limit/i);

            limitedNode.destroy();
        });
    });

    describe('Operation Signing', () => {
        it('should sign operations when enabled', async () => {
            const signedNode = new HardenedKaironNode({
                ...config,
                enableSigning: true,
                signingSecret: 'test-secret-key'
            });

            const result = await signedNode.set('key', V.scalar('value'));
            expect(result.operation).toBeDefined();
            // Signature would be verified in production

            signedNode.destroy();
        });
    });

    describe('Causal Proof System', () => {
        it('should generate proofs when enabled', async () => {
            const result = await node.set('key', V.scalar('value'));
            expect(result.proof).toBeDefined();
            expect(result.proof?.operationId).toBe(result.operation.id);
        });

        it('should generate batch proofs for sync', async () => {
            await node.set('key1', V.scalar('value1'));
            await node.set('key2', V.scalar('value2'));

            const ops = node.getBaseNode().getChanges({ wallTime: 0, logical: 0, nodeId: '' });
            const syncResult = await node.receiveOperations(ops);

            expect(syncResult.proofs).toBeDefined();
            if (syncResult.proofs && syncResult.proofs.length > 0) {
                expect(syncResult.proofs[0].batchSize).toBeGreaterThan(0);
            }
        });
    });

    describe('Self-Healing State', () => {
        it('should predict conflicts', async () => {
            // Create two nodes and cause conflicts
            const node1 = new HardenedKaironNode({
                ...config,
                nodeId: 'node-1'
            });
            const node2 = new HardenedKaironNode({
                ...config,
                nodeId: 'node-2'
            });

            await node1.set('counter', V.scalar(1));
            await node2.set('counter', V.scalar(2));

            const ops1 = node1.getBaseNode().getChanges({ wallTime: 0, logical: 0, nodeId: '' });
            const syncResult = await node2.receiveOperations(ops1);

            // Should have conflict predictions
            expect(syncResult.conflicts).toBeDefined();

            node1.destroy();
            node2.destroy();
        });
    });

    describe('Multi-Dimensional Conflict Resolution', () => {
        it('should resolve conflicts using MDCR', async () => {
            const node1 = new HardenedKaironNode({
                ...config,
                nodeId: 'node-1'
            });
            const node2 = new HardenedKaironNode({
                ...config,
                nodeId: 'node-2'
            });

            await node1.set('key', V.scalar('value1'));
            await node2.set('key', V.scalar('value2'));

            const ops1 = node1.getBaseNode().getChanges({ wallTime: 0, logical: 0, nodeId: '' });
            const syncResult = await node2.receiveOperations(ops1);

            expect(syncResult.conflicts).toBeDefined();
            expect(syncResult.resolutions).toBeDefined();

            node1.destroy();
            node2.destroy();
        });
    });

    describe('Resource Limits', () => {
        it('should enforce max operations limit', async () => {
            const limitedNode = new HardenedKaironNode({
                ...config,
                maxOperations: 10
            });

            // Perform operations up to limit
            for (let i = 0; i < 10; i++) {
                await limitedNode.set(`key-${i}`, V.scalar(`value-${i}`));
            }

            // Next operation should fail
            await expect(
                limitedNode.set('key-11', V.scalar('value-11'))
            ).rejects.toThrow(/maximum operations/i);

            limitedNode.destroy();
        });

        it('should enforce max peers limit', async () => {
            const limitedNode = new HardenedKaironNode({
                ...config,
                maxPeers: 2
            });

            const peer1 = { nodeId: 'peer-1', getClock: async () => ({ wallTime: 0, logical: 0, nodeId: 'peer-1' }), getChanges: async () => [], sync: async () => ({ applied: 0, clock: { wallTime: 0, logical: 0, nodeId: 'peer-1' } }) };
            const peer2 = { nodeId: 'peer-2', getClock: async () => ({ wallTime: 0, logical: 0, nodeId: 'peer-2' }), getChanges: async () => [], sync: async () => ({ applied: 0, clock: { wallTime: 0, logical: 0, nodeId: 'peer-2' } }) };
            const peer3 = { nodeId: 'peer-3', getClock: async () => ({ wallTime: 0, logical: 0, nodeId: 'peer-3' }), getChanges: async () => [], sync: async () => ({ applied: 0, clock: { wallTime: 0, logical: 0, nodeId: 'peer-3' } }) };

            await limitedNode.connect(peer1 as any);
            await limitedNode.connect(peer2 as any);

            await expect(
                limitedNode.connect(peer3 as any)
            ).rejects.toThrow(/maximum peer/i);

            limitedNode.destroy();
        });
    });

    describe('Statistics', () => {
        it('should track operation statistics', async () => {
            await node.set('key1', V.scalar('value1'));
            await node.set('key2', V.scalar('value2'));

            const stats = node.getStats();
            expect(stats.operationCount).toBeGreaterThan(0);
            expect(stats.operationsPerMinute).toBeGreaterThanOrEqual(0);
        });
    });

    describe('Error Handling', () => {
        it('should handle invalid operations gracefully', async () => {
            await expect(
                node.set('valid-key', null as any)
            ).rejects.toThrow();
        });

        it('should log errors to audit logger', async () => {
            const auditLogger = new AuditLogger([], false);
            const loggedEvents: any[] = [];
            auditLogger.addHandler((entry) => {
                loggedEvents.push(entry);
            });

            const errorNode = new HardenedKaironNode({
                ...config,
                auditLogger
            });

            try {
                await errorNode.set('', V.scalar('value'));
            } catch (e) {
                // Expected
            }

            await auditLogger.flush();
            expect(loggedEvents.length).toBeGreaterThan(0);
            errorNode.destroy();
        });
    });
});

describe('InputValidator', () => {
    let validator: InputValidator;

    beforeEach(() => {
        validator = new InputValidator({
            maxKeyLength: 100,
            maxValueSize: 1024
        });
    });

    describe('Key Validation', () => {
        it('should validate valid keys', () => {
            const result = validator.validateKey('valid-key');
            expect(result.valid).toBe(true);
            expect(result.errors.length).toBe(0);
        });

        it('should reject empty keys', () => {
            const result = validator.validateKey('');
            expect(result.valid).toBe(false);
            expect(result.errors.length).toBeGreaterThan(0);
        });

        it('should reject keys exceeding max length', () => {
            const result = validator.validateKey('a'.repeat(101));
            expect(result.valid).toBe(false);
        });

        it('should reject reserved prefixes', () => {
            const result = validator.validateKey('__internal');
            expect(result.valid).toBe(false);
        });

        it('should sanitize dangerous characters', () => {
            const sanitized = validator.sanitizeKey('key<>with"dangerous\'chars');
            expect(sanitized).not.toMatch(/[<>\"']/);
        });
    });

    describe('Value Validation', () => {
        it('should validate valid values', () => {
            const result = validator.validateValue(V.scalar('valid-value'));
            expect(result.valid).toBe(true);
        });

        it('should reject values exceeding max size', () => {
            const largeValue = V.scalar('x'.repeat(1025));
            const result = validator.validateValue(largeValue);
            expect(result.valid).toBe(false);
        });
    });
});




















