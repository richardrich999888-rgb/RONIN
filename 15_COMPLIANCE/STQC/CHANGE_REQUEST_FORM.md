# KAIRON CHANGE REQUEST FORM (STQC-005)

**Document ID:** KAIRON-CRF-[YYYY]-[SEQ]  
**Status:** TEMPLATE  
**Company:** VANIAN Technologies Pvt Ltd  

---

## 1. REQUESTOR INFORMATION
- **Name:**
- **Department:**
- **Date of Request:**

## 2. CHANGE DESCRIPTION
- **System Component:** (e.g., Core, Enforcement, Sync)
- **Nature of Change:** [ ] Bug Fix [ ] Compliance Requirement [ ] Security Patch [ ] Other
- **Description of Change:**
- **Reason for Change:** (Justify why this is allowed during Code Freeze)

## 3. IMPACT ANALYSIS
- **Affected Artifacts:** (Files, Docs, Tests)
- **Security Impact:** [ ] None [ ] Positive [ ] Negative (If negative, explain mitigation)
- **Functional Impact:** Does this change the deterministic behavior? [ ] Yes [ ] No

## 4. VERIFICATION PLAN
- **Unit Tests to Run:**
- **Formal Verification Impact:** (Does this require re-running TLA+ checks?)
- **Regression Test Result:** (Link to build/test log)

## 5. APPROVAL (STQC CODE FREEZE PROTOCOL)
- **Technical Lead Approval:** ____________________ Date: __________
- **CISO Approval:** ____________________ Date: __________

---
**Note:** During the STQC Certification window, only "Security Critical" or "Auditor Requested" changes are permitted.
