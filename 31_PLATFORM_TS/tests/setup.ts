/**
 * Test setup - Mock browser APIs for Node.js environment
 */

// Mock IndexedDB for Node.js tests
if (typeof global.indexedDB === 'undefined') {
    (global as any).indexedDB = {
        open: jest.fn(),
        deleteDatabase: jest.fn(),
    };
}

// Mock IDBDatabase
(global as any).IDBDatabase = class IDBDatabase {};
(global as any).IDBVersionChangeEvent = class IDBVersionChangeEvent {};
(global as any).IDBOpenDBRequest = class IDBOpenDBRequest {};




















