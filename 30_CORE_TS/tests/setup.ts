import { V } from '../src/types';

/**
 * KAIRON Test Setup
 * Global test configuration and mocks
 */

// Increase timeout for async tests
jest.setTimeout(30000);

// Mock console to reduce noise
global.console = {
    ...console,
    log: jest.fn(),
    debug: jest.fn(),
    info: jest.fn(),
    warn: jest.fn(),
    // Keep error for debugging
    error: console.error
};

// Mock crypto for consistent test results
const mockCrypto = {
    randomBytes: jest.fn((size: number) => {
        const buffer = Buffer.alloc(size);
        for (let i = 0; i < size; i++) {
            buffer[i] = Math.floor(Math.random() * 256);
        }
        return buffer;
    }),
    createHash: jest.requireActual('crypto').createHash,
    createCipheriv: jest.requireActual('crypto').createCipheriv,
    createDecipheriv: jest.requireActual('crypto').createDecipheriv,
    scryptSync: jest.requireActual('crypto').scryptSync,
    createVerify: jest.requireActual('crypto').createVerify
};

jest.mock('crypto', () => mockCrypto);

// Mock process.memoryUsage for consistent tests
const originalMemoryUsage = process.memoryUsage;
process.memoryUsage = () => ({
    rss: 100 * 1024 * 1024, // 100 MB
    heapTotal: 50 * 1024 * 1024, // 50 MB
    heapUsed: 30 * 1024 * 1024, // 30 MB (60% used)
    external: 10 * 1024 * 1024,
    arrayBuffers: 5 * 1024 * 1024
});

// Mock process.cpuUsage
process.cpuUsage = () => ({
    user: 100000,
    system: 50000
});

// Clean up after all tests
afterAll(() => {
    process.memoryUsage = originalMemoryUsage;
});

// Global test utilities
global.testUtils = {
    wait: (ms: number) => new Promise(resolve => setTimeout(resolve, ms)),

    mockState: (overrides = {}) => ({
        'user:1': V.scalar('Test User'),
        'counter:1': V.scalar(42),
        ...overrides
    }),

    mockOperation: (overrides = {}) => ({
        id: `op-${Date.now()}`,
        type: 'set',
        key: 'test:key',
        payload: V.scalar('test-value'),
        clock: { wallTime: Date.now(), logical: 1, nodeId: 'test-node' },
        deps: [],
        identity: 'test-identity',
        hash: '',
        ...overrides
    })
};

// Extend Jest matchers
expect.extend({
    toBeWithinRange(received: number, floor: number, ceiling: number) {
        const pass = received >= floor && received <= ceiling;
        if (pass) {
            return {
                message: () => `expected ${received} not to be within range ${floor} - ${ceiling}`,
                pass: true
            };
        } else {
            return {
                message: () => `expected ${received} to be within range ${floor} - ${ceiling}`,
                pass: false
            };
        }
    }
});

declare global {
    namespace jest {
        interface Matchers<R> {
            toBeWithinRange(floor: number, ceiling: number): R;
        }
    }

    var testUtils: {
        wait: (ms: number) => Promise<void>;
        mockState: (overrides?: Record<string, any>) => Record<string, any>;
        mockOperation: (overrides?: Record<string, any>) => any;
    };
}

export { };
