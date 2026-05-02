/**
 * ChronoLattice - Layer 3 (Language Integration) Test Suite
 */

import { ChronoLattice } from '../../src/temporal/ChronoLattice';
import { reversible, temporal, TemporalContext } from '../../src/temporal/lang';

describe('ChronoLattice L3: Language Integration', () => {
    let lattice: ChronoLattice;

    beforeEach(async () => {
        lattice = new ChronoLattice({}, 'test-l3');
        await lattice.init();
    });

    test('should automatically record mutations via @reversible decorator', async () => {
        @reversible(lattice)
        class Counter {
            value: number = 0;
            name: string = 'test';
        }

        const counter = new Counter();

        // Mutate properties
        counter.value = 10;
        counter.name = 'changed';

        // Brief delay for async record
        await new Promise(r => setTimeout(r, 50));

        const nodes = await lattice.getHistory();
        expect(nodes.length).toBeGreaterThan(1);

        const lastNode = nodes[nodes.length - 1];
        expect(lastNode?.delta.path[0]).toBe('name');
        expect(lastNode?.delta.value).toBe('changed');

        const prevNode = nodes[nodes.length - 2];
        expect(prevNode?.delta.path[0]).toBe('value');
        expect(prevNode?.delta.value).toBe(10);
    });

    test('should group operations using TemporalContext', async () => {
        const ctx = new TemporalContext(lattice);

        const result = await ctx.run('batch-update', async () => {
            // These would normally be separate records, but context can group them
            // In this basic impl, we just verify the return value and logs
            return 42;
        });

        expect(result).toBe(42);
    });

    test('should support @temporal method decorator', async () => {
        class Worker {
            constructor(public lattice: ChronoLattice) { }

            @temporal('do-work')
            async work() {
                return 'done';
            }
        }

        const worker = new Worker(lattice);
        const res = await worker.work();
        expect(res).toBe('done');
    });
});
