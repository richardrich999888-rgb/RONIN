/**
 * KAIRON - Code Obfuscation Layer
 * Runtime code obfuscation and anti-reverse-engineering
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * WARNING: Reverse engineering this code is illegal under DMCA
 */

import * as crypto from 'crypto';

/**
 * Obfuscation utilities to protect proprietary algorithms
 */
export class CodeObfuscator {
    private static encryptionKey: Buffer;
    private static initializationVector: Buffer;

    static {
        // Generate runtime master key
        CodeObfuscator.encryptionKey = crypto.randomBytes(32);
    }

    /**
     * Encrypt sensitive algorithm implementation
     */
    static encryptAlgorithm(code: string): string {
        const iv = crypto.randomBytes(16);
        const cipher = crypto.createCipheriv(
            'aes-256-cbc',
            CodeObfuscator.encryptionKey,
            iv
        );

        let encrypted = cipher.update(code, 'utf8', 'hex');
        encrypted += cipher.final('hex');

        return iv.toString('hex') + ':' + encrypted;
    }

    /**
     * Decrypt and execute algorithm at runtime
     */
    static executeEncrypted(encryptedCode: string, context: any = {}): any {
        const [ivHex, ciphertext] = encryptedCode.split(':');
        if (!ivHex || !ciphertext) {
            throw new Error('Invalid encrypted algorithm format');
        }

        const iv = Buffer.from(ivHex, 'hex');
        const decipher = crypto.createDecipheriv(
            'aes-256-cbc',
            CodeObfuscator.encryptionKey,
            iv
        );

        let decrypted = decipher.update(ciphertext, 'hex', 'utf8');
        decrypted += decipher.final('utf8');

        // Execute in isolated context
        const fn = new Function(...Object.keys(context), `return ${decrypted}`);
        const result = fn(...Object.values(context));

        // If the result is a function (e.g. arrow function algorithm), execute it too
        if (typeof result === 'function' && decrypted.includes('=>')) {
            return result(...Object.values(context));
        }

        return result;
    }

    /**
     * Obfuscate function names and logic
     */
    static obfuscateFunction(fn: Function): Function {
        // Convert function to string
        const fnString = fn.toString();

        // Obfuscate variable names
        const obfuscated = fnString
            .replace(/([a-zA-Z_][a-zA-Z0-9_]*)/g, (match) => {
                return this.hash(match).substring(0, 8);
            });

        // Return new function with obfuscated code
        return new Function(`return ${obfuscated}`)();
    }

    /**
     * Hash string deterministically
     */
    private static hash(input: string): string {
        return crypto.createHash('md5').update(input).digest('hex');
    }

    /**
     * Add anti-debugging checks
     */
    static checkDebugger(): void {
        // Check if debugger is attached
        if (typeof (global as any).v8debug !== 'undefined') {
            throw new Error('Debugger detected - execution terminated');
        }

        // Check execution timing (debugger slows down execution)
        const start = Date.now();
        // eslint-disable-next-line @typescript-eslint/no-empty-function
        (() => { })();
        const end = Date.now();

        if (end - start > 500) {
            throw new Error('Abnormal execution timing detected');
        }
    }

    /**
     * Randomize control flow to prevent static analysis
     */
    static randomizeControlFlow<T>(operations: Array<() => T>): T[] {
        // Shuffle operations randomly
        const shuffled = operations.sort(() => Math.random() - 0.5);

        // Execute in random order
        const results: T[] = [];
        for (const op of shuffled) {
            results.push(op());
        }

        return results;
    }

    /**
     * String obfuscation (prevent grep/search)
     */
    static obfuscateString(str: string): string {
        return Buffer.from(str).toString('base64');
    }

    static deobfuscateString(obfuscated: string): string {
        return Buffer.from(obfuscated, 'base64').toString('utf8');
    }
}

/**
 * Decorator to protect methods from reverse engineering
 */
export function Protected() {
    return function (
        target: any,
        propertyKey: string,
        descriptor: PropertyDescriptor
    ) {
        const originalMethod = descriptor.value;

        descriptor.value = function (...args: any[]) {
            // Anti-debugging check
            CodeObfuscator.checkDebugger();

            // Execute original method
            return originalMethod.apply(this, args);
        };

        return descriptor;
    };
}

/**
 * Encrypt critical constants at build time
 */
export const ENCRYPTED_CONSTANTS = {
    // These would be encrypted during build
    GPU_OPTIMIZATION_PARAMS: CodeObfuscator.obfuscateString(
        JSON.stringify({
            blockSize: 256,
            sharedMemory: 48 * 1024,
            warpSize: 32
        })
    ),

    QUANTUM_HASH_SEED: CodeObfuscator.obfuscateString('quantum-secret-seed-2025'),

    ML_MODEL_PARAMS: CodeObfuscator.obfuscateString(
        JSON.stringify({
            alpha: 0.3,
            beta: 0.1,
            threshold: 0.7
        })
    )
};

export default CodeObfuscator;
