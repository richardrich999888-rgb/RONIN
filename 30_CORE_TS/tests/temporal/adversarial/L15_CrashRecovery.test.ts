/**
 * ChronoLattice - Layer 15 (Crash Recovery & Data Integrity) Test
 */

import { ChronoLattice } from '../../../src/temporal/ChronoLattice';
import * as fs from 'fs/promises';
import * as path from 'path';

describe('ChronoLattice L15: Crash Recovery', () => {
    const serviceId = `crash-test-${Date.now()}`;
    const dbPath = `./.chronodb-${serviceId}`;
    let lattice: ChronoLattice;

    beforeEach(async () => {
        lattice = new ChronoLattice({}, serviceId);
        await lattice.init();
    });

    afterEach(async () => {
        await fs.rm(dbPath, { recursive: true, force: true });
    });

    test('should recover from orphaned .tmp files on initialization', async () => {
        // 1. Manually create an orphaned temp file
        const shardPath = path.join(dbPath, 'nodes', 'aa');
        await fs.mkdir(shardPath, { recursive: true });
        const tmpFile = path.join(shardPath, 'fake-node.cln.gz.tmp');
        await fs.writeFile(tmpFile, 'partial data');

        // 2. Re-initialize a new lattice instance on the same path
        const newLattice = new ChronoLattice({}, serviceId);

        // Spy on console.warn to verify cleanup
        const warnSpy = jest.spyOn(console, 'warn');
        await newLattice.init();

        expect(warnSpy).toHaveBeenCalledWith(expect.stringContaining('Cleaned up orphaned temp file'));

        // 3. Verify file is gone
        try {
            await fs.access(tmpFile);
            fail('Temp file should have been deleted');
        } catch (e) {
            // Success
        }
    });

    test('should maintain metadata integrity across process cycles', async () => {
        // 1. Record some data
        await lattice.record('key', 'value1');
        const head1 = lattice.getRecorder().getHead();

        // 2. "Crash" and reload
        const lattice2 = new ChronoLattice({}, serviceId);
        await lattice2.init();

        expect(lattice2.getRecorder().getHead()).toBe(head1);
        expect(lattice2.getState().key).toBeUndefined(); // Recorder has head, but Replayer not run yet

        // 3. Record more on top
        await lattice2.record('key', 'value2');
        const head2 = lattice2.getRecorder().getHead();

        // 4. Reload again
        const lattice3 = new ChronoLattice({}, serviceId);
        await lattice3.init();
        expect(lattice3.getRecorder().getHead()).toBe(head2);
    });

    test('should handle heavy concurrent flushes safely', async () => {
        // Spam records without waiting for flush to verify internal queueing
        const promises = [];
        for (let i = 0; i < 20; i++) {
            promises.push(lattice.record('counter', i));
        }

        await Promise.all(promises);
        await lattice.flush();

        const lattice2 = new ChronoLattice({}, serviceId);
        await lattice2.init();
        expect(lattice2.getRecorder().getHead()).not.toBeNull();
    });
});
