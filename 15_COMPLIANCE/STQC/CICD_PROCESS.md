# CI/CD & BUILD LIFECYCLE DESCRIPTION (STQC-008)

**Company:** VANIAN Technologies Pvt Ltd  
**Project:** KAIRON  

---

## 1. ARCHITECTURE OF TRUST
KAIRON follows a "Linear Chain of Custody" for all build artifacts. Every transition from IDE to Deployment is cryptographically tracked.

## 2. BUILD LIFECYCLE PHASES

### Phase 1: Local Development (Hardened Node)
- Developers use `git` with **Signed Commits** (GPG or SSH keys).
- Local `pre-commit` hooks run `npm audit` and `StateHasher` unit tests.

### Phase 2: Integration & Verification (Private Repository)
- **Repository:** Private GitHub repository with branch protection rules.
- **Verification:** Every PR must pass the `formal` test suite (`tests/formal/`) before merging to `main`.
- **Static Analysis:** ESLint and TypeScript Strict Mode are enforced to prevent memory leaks and type-confusion attacks.

### Phase 3: Release Hardening (The Freeze)
- Release candidates are tagged with `vX.Y.Z-stqc-candidate`.
- A multi-stage `Dockerfile` is used to create a minimal, unprivileged container image.
- **Zero-Dependency Check:** Final builds are verified to ensure no `devDependencies` leak into the production image.

### Phase 4: Distribution
- Released binaries are accompanied by a **SHA-256 Manifest**.
- Distribution to clients occurs via secure, authenticated channels (e.g., Private Container Registry or Encrypted Storage).

## 3. MANUAL OVERRIDE PROTOCOLS
In "Emergency Hotfix" scenarios (P1 Incidents):
1. **Change Request:** Must be filed as per STQC-005.
2. **Review:** Peer review by a separate "Security Auditor" role is mandatory.
3. **Traceability:** The hotfix commit must link specifically to the Incident ID found in the `INCIDENT_RESPONSE_PLAN.md`.

---
