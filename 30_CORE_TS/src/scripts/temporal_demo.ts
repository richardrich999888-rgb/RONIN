/**
 * ChronoLattice Phase 8 Demo: Language + Governance + Economics
 */

import { ChronoLattice } from './src/temporal/ChronoLattice';
import { reversible, temporal, TemporalContext } from './src/temporal/lang';
import { TemporalCapability } from './src/temporal/policies/TemporalPolicyEngine';

async function runDemo() {
    console.log('--- ChronoLattice Layer 3 Demo: Language Integration ---');

    // 1. Setup Lattice with Admin Principal
    const serviceId = `demo-${Date.now()}`;
    const lattice = new ChronoLattice({}, serviceId);
    await lattice.init();

    // 2. Define a Reversible State Class
    @reversible(lattice)
    class AppState {
        userCount: number = 0;
        status: string = 'initializing';

        constructor(public lattice: ChronoLattice) { }

        @temporal('update-status')
        async updateStatus(newStatus: string) {
            this.status = newStatus;
            this.userCount++;
        }
    }

    const state = new AppState(lattice);

    // 3. Perform Reversible Actions
    console.log('\n[Action] Updating status...');
    await state.updateStatus('active');

    console.log('\n[Action] Manual property update...');
    state.userCount = 100; // Triggered by @reversible Proxy

    // 4. Use Context Manager for Grouped Changes
    const ctx = new TemporalContext(lattice);
    await ctx.run('bulk-update', async () => {
        state.status = 'maintenance';
        state.userCount = 50;
    });

    // 5. Inspect History
    console.log('\n[Lattice] Waiting for history to populate...');
    await new Promise(r => setTimeout(r, 200));

    console.log('\n[Lattice] History:');
    const history = await lattice.getHistory();
    history.forEach(node => {
        console.log(`  - Node ${node.id.substring(0, 8)}: ${node.delta.path.join('.')} = ${JSON.stringify(node.delta.value)} on ${node.metadata.branch}`);
    });

    // 6. Demonstrate Governance (Rewind)
    console.log('\n[Governance] Attempting unauthorized rewind as Guest...');
    lattice.setPrincipal({
        id: 'guest',
        role: 'viewer',
        capabilities: new Set([TemporalCapability.TEMPORAL_READ])
    });

    try {
        await lattice.seek(history[0]!.id);
    } catch (e: any) {
        console.log(`  Expected Error: ${e.message}`);
    }

    // 7. Successful Rewind as Admin
    console.log('\n[Governance] Rewinding as Admin...');
    lattice.setPrincipal({
        id: 'admin',
        role: 'admin',
        capabilities: new Set([TemporalCapability.TEMPORAL_REWIND])
    });

    await lattice.seek(history[0]!.id);
    console.log(`  Lattice Head is now: ${lattice.getRecorder().getHead()?.substring(0, 8)}`);
    console.log(`  Current State: ${JSON.stringify(lattice.getState())}`);

    console.log('\n--- Demo Complete ---');
}

runDemo().catch(err => {
    console.error(`Demo failed: ${err.message}`);
    process.exit(1);
});
