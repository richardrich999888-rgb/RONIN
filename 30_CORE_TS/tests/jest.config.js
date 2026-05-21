/**
 * KAIRON Test Configuration
 * Jest configuration for running all test suites
 */

module.exports = {
    preset: 'ts-jest',
    testEnvironment: 'node',
    rootDir: '..',
    testMatch: [
        '<rootDir>/tests/**/*.test.ts',
        '<rootDir>/core/tests/**/*.test.ts'
    ],
    moduleFileExtensions: ['ts', 'tsx', 'js', 'jsx', 'json'],
    transform: {
        '^.+\\.tsx?$': ['ts-jest', {
            tsconfig: 'tsconfig.json'
        }]
    },
    collectCoverage: true,
    coverageDirectory: '<rootDir>/coverage',
    coverageReporters: ['text', 'lcov', 'html'],
    coverageThreshold: {
        global: {
            branches: 70,
            functions: 80,
            lines: 80,
            statements: 80
        }
    },
    testTimeout: 30000,
    verbose: true,
    moduleNameMapper: {
        '^@kairon/(.*)$': '<rootDir>/core/src/$1'
    },
    setupFilesAfterEnv: ['<rootDir>/core/tests/setup.ts'],
    testPathIgnorePatterns: [
        '/node_modules/',
        '/dist/'
    ],
    globals: {
        'ts-jest': {
            diagnostics: false
        }
    }
};
