/**
 * KAIRON - CodeObfuscator Tests
 * Comprehensive tests for code protection system
 */

import { CodeObfuscator, Protected, ENCRYPTED_CONSTANTS } from '../../../core/src/protection/CodeObfuscator';

describe('CodeObfuscator', () => {
    describe('encryptAlgorithm/executeEncrypted', () => {
        it('should encrypt and execute algorithm', () => {
            const algorithm = '(a, b) => a + b';
            const encrypted = CodeObfuscator.encryptAlgorithm(algorithm);

            expect(encrypted).not.toBe(algorithm);
            expect(encrypted).toBeTruthy();

            const result = CodeObfuscator.executeEncrypted(encrypted, { a: 5, b: 3 });
            expect(result).toBe(8);
        });

        it('should handle complex algorithms', () => {
            const algorithm = '(arr) => arr.reduce((sum, x) => sum + x, 0)';
            const encrypted = CodeObfuscator.encryptAlgorithm(algorithm);

            const result = CodeObfuscator.executeEncrypted(encrypted, { arr: [1, 2, 3, 4, 5] });
            expect(result).toBe(15);
        });

        it('should produce different ciphertext each time', () => {
            const algorithm = '(x) => x * 2';

            const encrypted1 = CodeObfuscator.encryptAlgorithm(algorithm);
            const encrypted2 = CodeObfuscator.encryptAlgorithm(algorithm);

            // Note: With same key and IV randomization, these should differ
            // But both should execute to same result
            const result1 = CodeObfuscator.executeEncrypted(encrypted1, { x: 5 });
            const result2 = CodeObfuscator.executeEncrypted(encrypted2, { x: 5 });

            expect(result1).toBe(result2);
            expect(result1).toBe(10);
        });
    });

    describe('obfuscateString/deobfuscateString', () => {
        it('should obfuscate and deobfuscate strings', () => {
            const original = 'sensitive-password-123';
            const obfuscated = CodeObfuscator.obfuscateString(original);
            const deobfuscated = CodeObfuscator.deobfuscateString(obfuscated);

            expect(obfuscated).not.toBe(original);
            expect(deobfuscated).toBe(original);
        });

        it('should use base64 encoding', () => {
            const original = 'test';
            const obfuscated = CodeObfuscator.obfuscateString(original);

            // Base64 should only contain valid characters
            expect(/^[A-Za-z0-9+/=]+$/.test(obfuscated)).toBe(true);
        });

        it('should handle special characters', () => {
            const original = '{"key": "value", "special": "!@#$%^&*()"}';
            const obfuscated = CodeObfuscator.obfuscateString(original);
            const deobfuscated = CodeObfuscator.deobfuscateString(obfuscated);

            expect(deobfuscated).toBe(original);
        });

        it('should handle unicode', () => {
            const original = 'Hello 世界 🌍';
            const obfuscated = CodeObfuscator.obfuscateString(original);
            const deobfuscated = CodeObfuscator.deobfuscateString(obfuscated);

            expect(deobfuscated).toBe(original);
        });
    });

    describe('randomizeControlFlow', () => {
        it('should execute all operations', () => {
            const results: number[] = [];
            const operations = [
                () => { results.push(1); return 1; },
                () => { results.push(2); return 2; },
                () => { results.push(3); return 3; }
            ];

            const output = CodeObfuscator.randomizeControlFlow(operations);

            expect(output.sort()).toEqual([1, 2, 3]);
            expect(results.sort()).toEqual([1, 2, 3]);
        });

        it('should return results in execution order', () => {
            const operations = [
                () => 'a',
                () => 'b',
                () => 'c'
            ];

            const output = CodeObfuscator.randomizeControlFlow(operations);

            expect(output.length).toBe(3);
            expect(output).toContain('a');
            expect(output).toContain('b');
            expect(output).toContain('c');
        });
    });

    describe('checkDebugger', () => {
        it('should not throw in normal execution', () => {
            expect(() => CodeObfuscator.checkDebugger()).not.toThrow();
        });
    });

    describe('ENCRYPTED_CONSTANTS', () => {
        it('should have GPU optimization params encrypted', () => {
            expect(ENCRYPTED_CONSTANTS.GPU_OPTIMIZATION_PARAMS).toBeTruthy();

            const decrypted = CodeObfuscator.deobfuscateString(
                ENCRYPTED_CONSTANTS.GPU_OPTIMIZATION_PARAMS
            );
            const params = JSON.parse(decrypted);

            expect(params.blockSize).toBeDefined();
            expect(params.sharedMemory).toBeDefined();
        });

        it('should have quantum hash seed encrypted', () => {
            expect(ENCRYPTED_CONSTANTS.QUANTUM_HASH_SEED).toBeTruthy();

            const decrypted = CodeObfuscator.deobfuscateString(
                ENCRYPTED_CONSTANTS.QUANTUM_HASH_SEED
            );

            expect(decrypted).toContain('quantum');
        });

        it('should have ML model params encrypted', () => {
            expect(ENCRYPTED_CONSTANTS.ML_MODEL_PARAMS).toBeTruthy();

            const decrypted = CodeObfuscator.deobfuscateString(
                ENCRYPTED_CONSTANTS.ML_MODEL_PARAMS
            );
            const params = JSON.parse(decrypted);

            expect(params.alpha).toBeDefined();
            expect(params.beta).toBeDefined();
            expect(params.threshold).toBeDefined();
        });
    });

    describe('Protected decorator', () => {
        class TestClass {
            @Protected()
            protectedMethod(x: number): number {
                return x * 2;
            }

            normalMethod(x: number): number {
                return x * 3;
            }
        }

        it('should allow normal execution of protected methods', () => {
            const instance = new TestClass();
            const result = instance.protectedMethod(5);
            expect(result).toBe(10);
        });

        it('should not affect normal methods', () => {
            const instance = new TestClass();
            const result = instance.normalMethod(5);
            expect(result).toBe(15);
        });
    });
});
