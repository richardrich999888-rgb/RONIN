import { ChronoLattice } from '../../src/temporal/ChronoLattice';
import { TemporalCapability, TemporalPrincipal } from '../../src/temporal/policies/TemporalPolicyEngine';

describe('L4: Temporal Governance (RFC 0004)', () => {
    const ADMIN: TemporalPrincipal = {
        id: 'admin',
        role: 'admin',
        capabilities: new Set([TemporalCapability.TEMPORAL_REWIND, TemporalCapability.TEMPORAL_BRANCH])
    };

    const DEV: TemporalPrincipal = {
        id: 'dev',
        role: 'developer',
        capabilities: new Set([TemporalCapability.TEMPORAL_BRANCH])
    };

    let lattice: ChronoLattice;

    beforeEach(async () => {
        // Initialize with ADMIN as permitted
        lattice = new ChronoLattice({}, 'gov-lattice', ADMIN);
        await lattice.init();
    });

    test('should allow authorized rewind', async () => {
        const n1 = await lattice.record('x', 1);
        const n2 = await lattice.record('x', 2);

        await expect(lattice.seek(n1)).resolves.not.toThrow();
    });

    test('should deny unauthorized rewind', async () => {
        const n1 = await lattice.record('x', 1);
        const n2 = await lattice.record('x', 2);

        lattice.setPrincipal(DEV);

        await expect(lattice.seek(n1)).rejects.toThrow('Access Denied');
    });

    test('should allow authorized branch', () => {
        lattice.setPrincipal(DEV);
        expect(() => lattice.branch('dev-branch')).not.toThrow();
    });

    test('should audit actions', async () => {
        const n1 = await lattice.record('x', 1);
        await lattice.seek(n1);

        const audits = (lattice as any).audit.getLogs();
        expect(audits.length).toBeGreaterThan(0);
        expect(audits[0].result).toBe('ALLOWED');
    });
});
