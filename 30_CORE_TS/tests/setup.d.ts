/**
 * KAIRON Test Setup
 * Global test configuration and mocks
 */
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
export {};
