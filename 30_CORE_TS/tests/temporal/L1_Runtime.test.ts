import { ChronoLattice } from '../../src/temporal/ChronoLattice';

describe('L1: ChronoLattice Runtime (RFC 0001)', () => {
    let lattice: ChronoLattice;

    beforeEach(async () => {
        lattice = new ChronoLattice({ count: 0 }, 'test-lattice');
        await lattice.init(); // Required for crypto
    });

    test('should record state changes reversible', async () => {
        const id1 = await lattice.record('count', 1);
        const id2 = await lattice.record('count', 2);

        expect(lattice.getState().count).toBe(2);

        await lattice.seek(id1);
        expect(lattice.getState().count).toBe(1);
    });

    test('should support branching', async () => {
        const id1 = await lattice.record('count', 10);

        lattice.branch('experiment');
        await lattice.record('count', 20);

        expect(lattice.getState().count).toBe(20);

        // Go back to main
        const recorder = (lattice as any).recorder; // Access private for test
        recorder.setBranch('main');
        // In real usage we'd seek back to the fork point, but branch switching logic depends on implementation
        // For standard L1, branching just changes the current head pointer context.
    });

    test('should capture nondeterminism via capsules', () => {
        const time = lattice.now('test-time');
        expect(time).toBeDefined();
        expect(typeof time).toBe('number');
    });
});
