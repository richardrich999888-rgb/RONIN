# AVEG Documentation Index

This directory contains all documentation for AVEG (Adaptive Vector Execution Grid).

## Core Documents

### Technical Specifications
1. **[SYSTEM_DESIGN.md](SYSTEM_DESIGN.md)** - IEEE 1016 compliant system design document
2. **[ANNEXURE_A_TECHNICAL_EVIDENCE.md](ANNEXURE_A_TECHNICAL_EVIDENCE.md)** - STQC compliance report with TRL-3 verification
3. **[README.md](README.md)** - Architecture overview and quick start
4. **[BUILD.md](BUILD.md)** - Platform-specific build instructions

### Configuration
5. **[sovereign.toml](sovereign.toml)** - SYNTRIASS identity manifest
6. **[.idx/dev.nix](.idx/dev.nix)** - Project IDX environment configuration

## Document Purpose

### For Patent Filing
- SYSTEM_DESIGN.md - Complete architecture specification
- sovereign.toml - Inventor attribution
- ANNEXURE_A - Technical evidence of innovation

### For Investor Demonstrations
- README.md - Quick overview
- ANNEXURE_A - Performance verification
- SYSTEM_DESIGN.md - Technical depth

### For Government Procurement (DRDO/STQC)
- SYSTEM_DESIGN.md - IEEE 1016 compliance
- ANNEXURE_A - TRL-3 test report
- BUILD.md - Deployment instructions

### For Certification (CEMILAC/STQC)
- ANNEXURE_A - Compliance matrix
- SYSTEM_DESIGN.md - Requirements traceability
- Source code in `crates/` directory

## Quick Reference

| Document | Audience | Purpose |
|----------|----------|---------|
| SYSTEM_DESIGN.md | Engineers, Auditors | Complete architecture |
| ANNEXURE_A | DRDO, STQC | Compliance evidence |
| README.md | Developers | Getting started |
| BUILD.md | DevOps | Deployment |
| sovereign.toml | Legal, Patent Office | IP attribution |

## Export Instructions

### For PDF Submission
```bash
# Using Markdown to PDF (VS Code extension)
# Or use pandoc:
pandoc SYSTEM_DESIGN.md -o SYSTEM_DESIGN.pdf
pandoc ANNEXURE_A_TECHNICAL_EVIDENCE.md -o ANNEXURE_A.pdf
```

### For DRDO TDF Application
Attach:
1. SYSTEM_DESIGN.pdf
2. ANNEXURE_A.pdf
3. Source code archive (zip of `crates/` directory)

---

**VANIAN TECHNOLOGIES PRIVATE LIMITED**  
CIN: U62011AP2025PTC120239  
Chief Architect: Katta Naga Sri Ganesh
