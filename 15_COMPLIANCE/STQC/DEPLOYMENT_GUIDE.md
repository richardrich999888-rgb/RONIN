# KAIRON SECURE DEPLOYMENT GUIDE (STQC-003)

**Classification:** PUBLIC  
**Version:** 1.0.0  
**Effective Date:** 2025-12-25  

---

## 1. DEPLOYMENT PRE-REQUISITES

To meet STQC certification standards, KAIRON must be deployed on hardened infrastructure.

**Hardware Recommendations:**
*   **CPU:** Validated for AVX2 instructions (for accelerated crypto).
*   **RAM:** Minimum 8GB ECC Memory.
*   **Storage:** SSD with NVMe preferred (for rigorous log appending).

**Operating System:**
*   Linux Kernel 5.10+ (LTS).
*   SELinux enforced.
*   File descriptors file limit (`ulimit -n`) set to 65535.

---

## 2. INSTALLATION PROCEDURE

### 2.1 Binary Verification
Do not trust the binary blindly. Verify the checksum before execution.
```bash
sha256sum kairon-node
# Expected: <OFFICIAL_RELEASE_HASH>
```

### 2.2 File System Permissions
The KAIRON data directory must be owned strictly by the dedicated `kairon` user.
```bash
groupadd kairon
useradd -r -g kairon -s /sbin/nologin kairon
mkdir -p /var/lib/kairon
chown -R kairon:kairon /var/lib/kairon
chmod 700 /var/lib/kairon  # Only owner can read/write
```

---

## 3. SECURITY CONFIGURATION

### 3.1 Enabling TLS (Mandatory)
KAIRON will refuse to peer over public networks without TLS.
Edit `kairon.yaml`:
```yaml
network:
  tls:
    enabled: true
    cert_file: "/etc/kairon/certs/node.crt"
    key_file: "/etc/kairon/certs/node.key"
    ca_file: "/etc/kairon/certs/ca.crt"
```

### 3.2 Configuring the Execution Gate
Ensure all guards are active in production.
```yaml
security:
  execution_gate:
    enable_identity_guard: true
    enable_capability_guard: true
    enable_rate_limit: true
    enable_resource_guard: true
```

### 3.3 Rate Limiting Defaults
Protect against DoS by setting reasonable defaults.
```yaml
limits:
  max_ops_per_second: 1000
  max_payload_size_bytes: 10485760 # 10MB
```

---

## 4. OPERATIONAL MONITORING

### 4.1 Log Rotation
KAIRON produces audit logs at `/var/log/kairon/audit.log`. Configure `logrotate` to retain logs for 365 days.

### 4.2 Health Checks
Monitor the `/healthz` endpoint on port 8080 (default).
*   `200 OK`: Node is healthy and participating in gossip.
*   `503 Service Unavailable`: Node is isolated or healing.

---

## 5. INCIDENT RESPONSE

**Scenario: Compromised Node Key**
1.  **Isolate:** Stop the KAIRON process immediately.
2.  **Revoke:** Issue a `CapabilityRevocation` op signed by the Root Authority for the compromised node ID.
3.  **Rotate:** Generate a new keypair and re-provision the node.
4.  **Audit:** Scan the log for any operations signed by the compromised key during the exposure window.

---
