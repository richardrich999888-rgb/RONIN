// using jest globals
import {
    createACL,
    grantPermission,
    checkPermission
} from '../../src/protocols/auth-merge';

describe('Auth-Before-Merge Protocol', () => {
    describe('ACL Enforcement', () => {
        it('should allow operation with valid permission', () => {
            let acl = createACL('doc1');
            const userKey = 'user-pqc-key-id';
            const userPubKey = new Uint8Array(32); // Mock

            acl = grantPermission(acl, userKey, userPubKey, 'write');

            const { hasPermission } = checkPermission(acl, userKey, 'write');
            expect(hasPermission).toBe(true);
        });

        it('should deny operation without permission', () => {
            let acl = createACL('doc1');
            const userKey = 'random-user';

            const { hasPermission } = checkPermission(acl, userKey, 'write');
            expect(hasPermission).toBe(false);
        });

        it('should respect permission types', () => {
            let acl = createACL('doc1');
            const userKey = 'readonly-user';
            const userPubKey = new Uint8Array(32);

            acl = grantPermission(acl, userKey, userPubKey, 'read');

            expect(checkPermission(acl, userKey, 'read').hasPermission).toBe(true);
            expect(checkPermission(acl, userKey, 'write').hasPermission).toBe(false);
        });
    });
});
