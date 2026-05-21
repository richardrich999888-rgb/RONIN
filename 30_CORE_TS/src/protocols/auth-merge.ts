/**
 * NOVEL COMPONENT #7: Auth-Before-Merge Protocol
 */

export interface AccessControlList {
    resourceId: string;
    permissions: Map<string, string[]>; // keyId -> permissions
}

export function createACL(resourceId: string): AccessControlList {
    return { resourceId, permissions: new Map() };
}

export function grantPermission(
    acl: AccessControlList,
    keyId: string,
    publicKey: Uint8Array,
    permission: string
): AccessControlList {
    const newPerms = new Map(acl.permissions);
    const existing = newPerms.get(keyId) || [];
    if (!existing.includes(permission)) {
        newPerms.set(keyId, [...existing, permission]);
    }
    return { ...acl, permissions: newPerms };
}

export function checkPermission(
    acl: AccessControlList,
    keyId: string,
    requiredPermission: string
): { hasPermission: boolean } {
    const perms = acl.permissions.get(keyId) || [];

    // Check direct permission or admin/root
    const has = perms.includes(requiredPermission) || perms.includes('admin') || perms.includes('*');
    return { hasPermission: has };
}

export class AuthenticatedMergeHandler {
    // ... logic for integrating checkPermission into CRDT merge
}
