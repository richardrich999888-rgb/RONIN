/**
 * KAIRON - BuildVerifier Tests
 * Comprehensive tests for build verification system
 */

import { BuildVerifier, AntiForkWatermark } from '../../../core/src/protection/BuildVerifier';

describe('BuildVerifier', () => {
    describe('verifyBuild', () => {
        it('should return boolean result', async () => {
            const result = await BuildVerifier.verifyBuild();
            expect(typeof result).toBe('boolean');
        });

        it('should handle missing manifest gracefully', async () => {
            // Should not throw, just return false
            const result = await BuildVerifier.verifyBuild();
            expect(typeof result).toBe('boolean');
        });
    });

    describe('getBuildInfo', () => {
        it('should return build manifest or null', () => {
            const info = BuildVerifier.getBuildInfo();
            expect(info === null || typeof info === 'object').toBe(true);
        });

        it('should have correct structure if manifest exists', async () => {
            await BuildVerifier.verifyBuild();
            const info = BuildVerifier.getBuildInfo();

            if (info) {
                expect(info).toHaveProperty('version');
                expect(info).toHaveProperty('buildDate');
                expect(info).toHaveProperty('gitCommit');
                expect(info).toHaveProperty('signature');
                expect(info).toHaveProperty('files');
            }
        });
    });

    describe('isOfficialBuild', () => {
        it('should return boolean', () => {
            const result = BuildVerifier.isOfficialBuild();
            expect(typeof result).toBe('boolean');
        });
    });
});

describe('AntiForkWatermark', () => {
    describe('inject', () => {
        it('should inject watermark into code', () => {
            const code = 'function test() { return 42; }';
            const buildId = 'abc123';

            const watermarked = AntiForkWatermark.inject(code, buildId);

            expect(watermarked).toContain(buildId);
            expect(watermarked).toContain('SYNTRIASS');
            expect(watermarked).toContain(code);
        });

        it('should include build id in watermark', () => {
            const code = 'const x = 1;';
            const buildId = 'build-12345-xyz';

            const watermarked = AntiForkWatermark.inject(code, buildId);

            expect(watermarked).toContain(`BUILD:${buildId}`);
        });

        it('should include timestamp', () => {
            const before = Date.now();
            const watermarked = AntiForkWatermark.inject('code', 'build-id');
            const after = Date.now();

            // Extract timestamp from watermark
            const match = watermarked.match(/SYNTRIASS:(\d+)/);
            expect(match).toBeTruthy();

            const timestamp = parseInt(match![1]);
            expect(timestamp).toBeGreaterThanOrEqual(before);
            expect(timestamp).toBeLessThanOrEqual(after);
        });
    });

    describe('detect', () => {
        it('should detect watermark in code', () => {
            const code = 'function test() { return 42; }';
            const buildId = 'abc123';

            const watermarked = AntiForkWatermark.inject(code, buildId);
            const detected = AntiForkWatermark.detect(watermarked);

            expect(detected).toBe(buildId);
        });

        it('should return null for non-watermarked code', () => {
            const code = 'function test() { return 42; }';

            const detected = AntiForkWatermark.detect(code);

            expect(detected).toBeNull();
        });

        it('should handle malformed watermarks', () => {
            const code = '/* BUILD: incomplete watermark */\nfunction test() {}';

            const detected = AntiForkWatermark.detect(code);

            expect(detected).toBeNull();
        });

        it('should detect watermark anywhere in code', () => {
            const buildId = 'unique-build-xyz';

            const codeWithWatermarkAtEnd =
                'function test() {}\n' +
                AntiForkWatermark.inject('', buildId);

            const detected = AntiForkWatermark.detect(codeWithWatermarkAtEnd);

            expect(detected).toBe(buildId);
        });
    });

    describe('round-trip', () => {
        it('should inject and detect correctly', () => {
            const testCases = [
                { code: 'simple', buildId: 'build1' },
                { code: 'function() { complex; }', buildId: 'build-2' },
                { code: '// comment\nconst x = 1;', buildId: 'build_3_long_id' }
            ];

            testCases.forEach(({ code, buildId }) => {
                const watermarked = AntiForkWatermark.inject(code, buildId);
                const detected = AntiForkWatermark.detect(watermarked);
                expect(detected).toBe(buildId);
            });
        });
    });
});
