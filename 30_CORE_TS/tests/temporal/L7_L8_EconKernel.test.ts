import { TemporalEconomicsEngine } from '../../src/temporal/economics/TemporalEconomicsEngine';
import { ChronoKernel } from '../../src/temporal/kernel/ChronoKernel';

describe('L7 & L8: Economics & Kernel (RFC 0007/0008)', () => {

    describe('Temporal Economics', () => {
        let econ: TemporalEconomicsEngine;

        beforeEach(() => {
            econ = new TemporalEconomicsEngine(100);
        });

        test('should charge for rewinds', () => {
            expect(econ.chargeRewind(5)).toBe(true);
            expect(econ.getBudget()).toBeLessThan(100);
        });

        test('should reject operations when over budget', () => {
            // Drain budget
            econ.chargeBranch('expensive'); // 50
            econ.chargeBranch('expensive'); // 50

            expect(econ.chargeMerge(5)).toBe(false);
        });
    });

    describe('ChronoOS Kernel', () => {
        let kernel: ChronoKernel;

        beforeEach(() => {
            kernel = new ChronoKernel();
        });

        test('should spawn temporal processes', async () => {
            const pid = await kernel.spawnProcess('test-proc');
            expect(pid).toBeGreaterThan(0);
        });

        test('should log reversible syscalls', async () => {
            const pid = await kernel.spawnProcess('io-bound');
            await expect(kernel.syscall(pid, 'write', { fd: 1 })).resolves.not.toThrow();
        });

        test('should perform system rewind', async () => {
            // System rewind shouldn't throw if economics allow
            await expect(kernel.systemRewind(Date.now())).resolves.not.toThrow();
        });
    });
});
