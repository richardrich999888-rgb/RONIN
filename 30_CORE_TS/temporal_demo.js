/**
 * ChronoLattice Phase 8 Demo: Language + Governance + Economics
 */
var __decorate = (this && this.__decorate) || function (decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for (var i = decorators.length - 1; i >= 0; i--) if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
};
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
    let AppState = class AppState {
        lattice;
        userCount = 0;
        status = 'initializing';
        constructor(lattice) {
            this.lattice = lattice;
        }
        async updateStatus(newStatus) {
            this.status = newStatus;
            this.userCount++;
        }
    };
    __decorate([
        temporal('update-status')
    ], AppState.prototype, "updateStatus", null);
    AppState = __decorate([
        reversible(lattice)
    ], AppState);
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
        await lattice.seek(history[0].id);
    }
    catch (e) {
        console.log(`  Expected Error: ${e.message}`);
    }
    // 7. Successful Rewind as Admin
    console.log('\n[Governance] Rewinding as Admin...');
    lattice.setPrincipal({
        id: 'admin',
        role: 'admin',
        capabilities: new Set([TemporalCapability.TEMPORAL_REWIND])
    });
    await lattice.seek(history[0].id);
    console.log(`  Lattice Head is now: ${lattice.getRecorder().getHead()?.substring(0, 8)}`);
    console.log(`  Current State: ${JSON.stringify(lattice.getState())}`);
    console.log('\n--- Demo Complete ---');
}
runDemo().catch(err => {
    console.error(`Demo failed: ${err.message}`);
    process.exit(1);
});
//# sourceMappingURL=data:application/json;base64,eyJ2ZXJzaW9uIjozLCJmaWxlIjoidGVtcG9yYWxfZGVtby5qcyIsInNvdXJjZVJvb3QiOiIiLCJzb3VyY2VzIjpbInRlbXBvcmFsX2RlbW8udHMiXSwibmFtZXMiOltdLCJtYXBwaW5ncyI6IkFBQUE7O0dBRUc7Ozs7Ozs7QUFFSCxPQUFPLEVBQUUsYUFBYSxFQUFFLE1BQU0sOEJBQThCLENBQUM7QUFDN0QsT0FBTyxFQUFFLFVBQVUsRUFBRSxRQUFRLEVBQUUsZUFBZSxFQUFFLE1BQU0scUJBQXFCLENBQUM7QUFDNUUsT0FBTyxFQUFFLGtCQUFrQixFQUFFLE1BQU0sOENBQThDLENBQUM7QUFFbEYsS0FBSyxVQUFVLE9BQU87SUFDbEIsT0FBTyxDQUFDLEdBQUcsQ0FBQywwREFBMEQsQ0FBQyxDQUFDO0lBRXhFLHdDQUF3QztJQUN4QyxNQUFNLFNBQVMsR0FBRyxRQUFRLElBQUksQ0FBQyxHQUFHLEVBQUUsRUFBRSxDQUFDO0lBQ3ZDLE1BQU0sT0FBTyxHQUFHLElBQUksYUFBYSxDQUFDLEVBQUUsRUFBRSxTQUFTLENBQUMsQ0FBQztJQUNqRCxNQUFNLE9BQU8sQ0FBQyxJQUFJLEVBQUUsQ0FBQztJQUVyQixxQ0FBcUM7SUFFckMsSUFBTSxRQUFRLEdBQWQsTUFBTSxRQUFRO1FBSVM7UUFIbkIsU0FBUyxHQUFXLENBQUMsQ0FBQztRQUN0QixNQUFNLEdBQVcsY0FBYyxDQUFDO1FBRWhDLFlBQW1CLE9BQXNCO1lBQXRCLFlBQU8sR0FBUCxPQUFPLENBQWU7UUFBSSxDQUFDO1FBR3hDLEFBQU4sS0FBSyxDQUFDLFlBQVksQ0FBQyxTQUFpQjtZQUNoQyxJQUFJLENBQUMsTUFBTSxHQUFHLFNBQVMsQ0FBQztZQUN4QixJQUFJLENBQUMsU0FBUyxFQUFFLENBQUM7UUFDckIsQ0FBQztLQUNKLENBQUE7SUFKUztRQURMLFFBQVEsQ0FBQyxlQUFlLENBQUM7Z0RBSXpCO0lBVkMsUUFBUTtRQURiLFVBQVUsQ0FBQyxPQUFPLENBQUM7T0FDZCxRQUFRLENBV2I7SUFFRCxNQUFNLEtBQUssR0FBRyxJQUFJLFFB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TyxDQUFDLFFBQVEsRUFBRSxDQUFDLEVBQUUsQ0FBQyxDQUFDO0lBRXRFLE9BQU8sQ0FBQyxHQUFHLENBQUMseUJBQXlCLENBQUMsQ0FBQztBQUMzQyxDQUFDO0FBRUQsT0FBTyxFQUFFLENBQUMsS0FBSyxDQUFDLEdBQUcsQ0FBQyxFQUFFO0lBQ2xCLE9BQU8sQ0FBQyxLQUFLLENBQUMsZ0JBQWdCLEdBQUcsQ0FBQyxPQUFPLEVBQUUsQ0FBQyxDQUFDO0lBQzdDLE9BQU8sQ0FBQyxJQUFJLENBQUMsQ0FBQyxDQUFDLENBQUM7QUFDcEIsQ0FBQyxDQUFDLENBQUMiLCJzb3VyY2VzQ29udGVudCI6WyIvKipcbiAqIENocm9ub0xhdHRpY2UgUGhhc2UgOCBEZW1vOiBMYW5ndWFnZSArIEdvdmVybmFuY2UgKyBFY29ub21pY3NcbiAqL1xuXG5pbXBvcnQgeyBDaHJvbm9MYXR0aWNlIH0gZnJvbSAnLi9zcmMvdGVtcG9yYWwvQ2hyb25vTGF0dGljZSc7XG5pbXBvcnQgeyByZXZlcnNpYmxlLCB0ZW1wb3JhbCwgVGVtcG9yYWxDb250ZXh0IH0gZnJvbSAnLi9zcmMvdGVtcG9yYWwvbGFuZyc7XG5pbXBvcnQgeyBUZW1wb3JhbENhcGFiaWxpdHkgfSBmcm9tICcuL3NyYy90ZW1wb3JhbC9wb2xpY2llcy9UZW1wb3JhbFBvbGljeUVuZ2luZSc7XG5cbmFzeW5jIGZ1bmN0aW9uIHJ1bkRlbW8oKSB7XG4gICAgY29uc29sZS5sb2coJy0tLSBDaHJvbm9MYXR0aWNlIExheWVyIDMgRGVtbzogTGFuZ3VhZ2UgSW50ZWdyYXRpb24gLS0tJyk7XG5cbiAgICAvLyAxLiBTZXR1cCBMYXR0aWNlIHdpdGggQWRtaW4gUHJpbmNpcGFsXG4gICAgY29uc3Qgc2VydmljZUlkID0gYGRlbW8tJHtEYXRlLm5vdygpfWA7XG4gICAgY29uc3QgbGF0dGljZSA9IG5ldyBDaHJvbm9MYXR0aWNlKHt9LCBzZXJ2aWNlSWQpO1xuICAgIGF3YWl0IGxhdHRpY2UuaW5pdCgpO1xuXG4gICAgLy8gMi4gRGVmaW5lIGEgUmV2ZXJzaWJsZSBTdGF0ZSBDbGFzc1xuICAgIEByZXZlcnNpYmxlKGxhdHRpY2UpXG4gICAgY2xhc3MgQXBwU3RhdGUge1xuICAgICAgICB1c2VyQ291bnQ6IG51bWJlciA9IDA7XG4gICAgICAgIHN0YXR1czogc3RyaW5nID0gJ2luaXRpYWxpemluZyc7XG5cbiAgICAgICAgY29uc3RydWN0b3IocHVibGljIGxhdHRpY2U6IENocm9ub0xhdHRpY2UpIHsgfVxuXG4gICAgICAgIEB0ZW1wb3JhbCgndXBkYXRlLXN0YXR1cycpXG4gICAgICAgIGFzeW5jIHVwZGF0ZVN0YXR1cyhuZXdTdGF0dXM6IHN0cmluZykge1xuICAgICAgICAgICAgdGhpcy5zdGF0dXMgPSBuZXdTdGF0dXM7XG4gICAgICAgICAgICB0aGlzLnVzZXJDb3VudCsrO1xuICAgICAgICB9XG4gICAgfVxuXG4gICAgY29uc3Qgc3RhdGUgPSBuZXcgQXBwU3RhdGUobGF0dGljZSk7XG5cbiAgICAvLyAzLiBQZXJmb3JtIFJldmVyc2libGUgQWN0aW9uc1xuICAgIGNvbnNvbGUubG9nKCdcXG5bQWN0aW9uXSBVcGRhdGluZyBzdGF0dXMuLi4nKTtcbiAgICBhd2FpdCBzdGF0ZS51cGRhdGVTdGF0dXMoJ2FjdGl2ZScpO1xuXG4gICAgY29uc29sZS5sb2coJ1xcbltBY3Rpb25dIE1hbnVhbCBwcm9wZXJ0eSB1cGRhdGUuLi4nKTtcbiAgICBzdGF0ZS51c2VyQ291bnQgPSAxMDA7IC8vIFRyaWdnZXJlZCBieSBAcmV2ZXJzaWJsZSBQcm94eVxuXG4gICAgLy8gNC4gVXNlIENvbnRleHQgTWFuYWdlciBmb3IgR3JvdXBlZCBDaGFuZ2VzXG4gICAgY29uc3QgY3R4ID0gbmV3IFRlbXBvcmFsQ29udGV4dChsYXR0aWNlKTtcbiAgICBhd2FpdCBjdHgucnVuKCdidWxrLXVwZGF0ZScsIGFzeW5jICgpID0+IHtcbiAgICAgICAgc3RhdGUuc3RhdHVzID0gJ21haW50ZW5hbmNlJztcbiAgICAgICAgc3RhdGUudXNlckNvdW50ID0gNTA7XG4gICAgfSk7XG5cbiAgICAvLyA1LiBJbnNwZWN0IEhpc3RvcnlcbiAgICBjb25zb2xlLmxvZygnXFxuW0xhdHRpY2VdIFdhaXRpbmcgZm9yIGhpc3RvcnkgdG8gcG9wdWxhdGUuLi4nKTtcbiAgICBhd2FpdCBuZXcgUHJvbWlzZShyID0+IHNldFRpbWVvdXQociwgMjAwKSk7XG5cbiAgICBjb25zb2xlLmxvZygnXFxuW0xhdHRpY2VdIEhpc3Rvcnk6Jyk7XG4gICAgY29uc3QgaGlzdG9yeSA9IGF3YWl0IGxhdHRpY2UuZ2V0SGlzdG9yeSgpO1xuICAgIGhpc3RvcnkuZm9yRWFjaChub2RlID0+IHtcbiAgICAgICAgY29uc29sZS5sb2coYCAgLSBOb2RlICR7bm9kZS5pZC5zdWJzdHJpbmcoMCwgOCl9OiAke25vZGUuZGVsdGEucGF0aC5qb2luKCcuJyl9ID0gJHtKU09OLnN0cmluZ2lmeShub2RlLmRlbHRhLnZhbHVlKX0gb24gJHtub2RlLm1ldGFkYXRhLmJyYW5jaH1gKTtcbiAgICB9KTtcblxuICAgIC8vIDYuIERlbW9uc3RyYXRlIEdvdmVybmFuY2UgKFJld2luZClcbiAgICBjb25zb2xlLmxvZygnXFxuW0dvdmVybmFuY2VdIEF0dGVtcHRpbmcgdW5hdXRob3JpemVkIHJld2luZCBhcyBHdWVzdC4uLicpO1xuICAgIGxhdHRpY2Uuc2V0UHJpbmNpcGFsKHtcbiAgICAgICAgaWQ6ICdndWVzdCcsXG4gICAgICAgIHJvbGU6ICd2aWV3ZXInLFxuICAgICAgICBjYXBhYmlsaXRpZXM6IG5ldyBTZXQoW1RlbXBvcmFsQ2FwYWJpbGl0eS5URU1QT1JBTF9SRUFEXSlcbiAgICB9KTtcblxuICAgIHRyeSB7XG4gICAgICAgIGF3YWl0IGxhdHRpY2Uuc2VlayhoaXN0b3J5WzBdIS5pZCk7XG4gICAgfSBjYXRjaCAoZTogYW55KSB7XG4gICAgICAgIGNvbnNvbGUubG9nKGAgIEV4cGVjdGVkIEVycm9yOiAke2UubWVzc2FnZX1gKTtcbiAgICB9XG5cbiAgICAvLyA3LiBTdWNjZXNzZnVsIFJld2luZCBhcyBBZG1pblxuICAgIGNvbnNvbGUubG9nKCdcXG5bR292ZXJuYW5jZV0gUmV3aW5kaW5nIGFzIEFkbWluLi4uJyk7XG4gICAgbGF0dGljZS5zZXRQcmluY2lwYWwoe1xuICAgICAgICBpZDogJ2FkbWluJyxcbiAgICAgICAgcm9sZTogJ2FkbWluJyxcbiAgICAgICAgY2FwYWJpbGl0aWVzOiBuZXcgU2V0KFtUZW1wb3JhbENhcGFiaWxpdHkuVEVNUE9SQUxfUkVXSU5EXSlcbiAgICB9KTtcblxuICAgIGF3YWl0IGxhdHRpY2Uuc2VlayhoaXN0b3J5WzBdIS5pZCk7XG4gICAgY29uc29sZS5sb2coYCAgTGF0dGljZSBIZWFkIGlzIG5vdzogJHtsYXR0aWNlLmdldFJlY29yZGVyKCkuZ2V0SGVhZCgpPy5zdWJzdHJpbmcoMCwgOCl9YCk7XG4gICAgY29uc29sZS5sb2coYCAgQ3VycmVudCBTdGF0ZTogJHtKU09OLnN0cmluZ2lmeShsYXR0aWNlLmdldFN0YXRlKCkpfWApO1xuXG4gICAgY29uc29sZS5sb2coJ1xcbi0tLSBEZW1vIENvbXBsZXRlIC0tLScpO1xufVxuXG5ydW5EZW1vKCkuY2F0Y2goZXJyID0+IHtcbiAgICBjb25zb2xlLmVycm9yKGBEZW1vIGZhaWxlZDogJHtlcnIubWVzc2FnZX1gKTtcbiAgICBwcm9jZXNzLmV4aXQoMSk7XG59KTtcbiJdfQ==