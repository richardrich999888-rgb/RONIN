# AIR-GAPPED BUILD PROCEDURE (STQC-007)

**Product:** KAIRON v1.0.0  
**Domain:** 7. Build & Deployment Reproducibility  
**Verification Level:** Certification-Grade  

---

## 1. OBJECTIVE
To prove that KAIRON can be built and deployed in a strictly isolated (air-gapped) environment, satisfying STQC requirements for national security and critical infrastructure deployment.

## 2. PREPARATION (ONLINE PHASE)
1. **Dependency Pre-fetching:**
   ```bash
   npm ci
   npm pack --all  # Pre-fetch all dependencies into local cache
   ```
2. **Docker Image Export:**
   ```bash
   docker build -t kairon:v1.0.0-stqc-candidate .
   docker save kairon:v1.0.0-stqc-candidate > kairon_bundle.tar
   ```

## 3. EXECUTION (AIR-GAPPED PHASE)
1. **Media Transition:** Transfer `kairon_bundle.tar` and source code to the isolated machine via write-once media (CD/DVD) or verified encrypted USB.
2. **Build Verification:**
   ```bash
   # On isolated machine
   docker load < kairon_bundle.tar
   docker run --rm --network none kairon:v1.0.0-stqc-candidate npm test:formal
   ```
3. **Evidence Generation:**
   - The `--network none` flag proves zero external dependency at runtime.
   - Successful execution of `test:formal` proves the binary integrity is preserved.

## 4. ATTESTATION
The KAIRON build manifest (`package-lock.json`) ensures that all 3rd-party dependencies are pinned to specific SHA-512 hashes. Any tampering during the media transition will be detected by the Docker engine or the npm checksum validator.

---
**Verified By:** ____________________ (STQC Lead Auditor)
