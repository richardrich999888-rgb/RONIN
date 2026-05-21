import { ChronoLattice } from '../../src/temporal/ChronoLattice';
import { SignedTranscript } from '../../src/temporal/Types';

describe('L2: Distributed Federation (RFC 0002)', () => {
    let serviceA: ChronoLattice;
    let serviceB: ChronoLattice;

    beforeEach(async () => {
        serviceA = new ChronoLattice({}, 'service-a');
        serviceB = new ChronoLattice({}, 'service-b');
        await serviceA.init();
        await serviceB.init();
    });

    test('should link external nodes', async () => {
        // Service B creates history
        const b1 = await serviceB.record('value', 100);
        const sig = (serviceB as any).recorder.getNode(b1).signature;

        // Service A links to it
        const linkId = await serviceA.linkExternal('service-b', b1, sig);

        expect(linkId).toContain('link:service-b');
        expect((serviceA as any).recorder.getNode(linkId)).toBeDefined();
    });

    test('should verify exported transcripts', async () => {
        const b1 = await serviceB.record('value', 500);
        const transcript = await serviceB.exportTranscript(b1, b1);

        const isValid = await serviceA.verifyTranscript(transcript, serviceB.getPublicKey());
        expect(isValid).toBe(true);
    });

    test('should reject invalid signatures', async () => {
        const b1 = await serviceB.record('value', 999);
        const transcript = await serviceB.exportTranscript(b1, b1);

        // Tamper with signature
        transcript.signatures[0] = transcript.signatures[0].split('').reverse().join('');

        const isValid = await serviceA.verifyTranscript(transcript, serviceB.getPublicKey());
        expect(isValid).toBe(false);
    });
});
