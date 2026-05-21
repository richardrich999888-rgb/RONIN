/**
 * ChronoLattice - Layer 15 (Property-Based Invariants) Test
 */

import { ChronoLattice } from '../../../src/temporal/ChronoLattice';

describe('ChronoLattice L15: Invariant Verification', () => {
    let lattice: ChronoLattice;

    beforeEach(async () => {
        lattice = new ChronoLattice({}, `inv-${Date.now()}`);
        await lattice.init();
    });

    test('should maintain state commutativity in disjoint branches', async () => {
        // 1. Initial State
        await lattice.record('total', 100);
        const rootHead = lattice.getRecorder().getHead()!;

        // 2. Branch A: Add 50
        await lattice.branch('branch-A');
        await lattice.record('total', 150);
        const headA = lattice.getRecorder().getHead()!;

        // 3. Branch B: Subtract 20 (starting from same root)
        await lattice.seek(rootHead);
        await lattice.branch('branch-B');
        await lattice.record('total', 80);
        const headB = lattice.getRecorder().getHead()!;

        // 4. Verify that each branch has its own independent reality
        await lattice.seek(headA);
        expect(lattice.getState().total).toBe(150);

        await lattice.seek(headB);
        expect(lattice.getState().total).toBe(80);
    });

    test('should correctly handle deep property mutations (Path Safety)', async () => {
        await lattice.record('users', {});
        await lattice.record('users.alice', { score: 10 });
        await lattice.record('users.alice.score', 20);

        expect(lattice.getState().users.alice.score).toBe(20);

        // Rewind 1 step
        const history = await lattice.getHistory();
        const prevNode = history[history.length - 2]!;
        await lattice.seek(prevNode.id);

        expect(lattice.getState().users.alice.score).toBe(10);
    });

    test('should prevent budget exhaustion (Temporal Economics Invariant)', async () => {
        // Verify that the economics engine is active and tracking costs
        // (Even if simplified in this implementation)
        const econ = (lattice as any).economics;
        expect(econ).toBeDefined();

        await lattice.record('a', 1);
        const balanceAfterRecord = econ.getBudget();

        await lattice.seek(lattice.getRecorder().getHead()!);
        const balanceAfterSeek = econ.getBudget();

        // Seek should also cost TCUs
        expect(balanceAfterSeek).toBeLessThan(balanceAfterRecord);
    });
});
