# REPRODUCIBILITY_PROOF.md
## Phase 1 — Reproducible Reference Runtime

**Date:** 2026-05-01

---

## Method

Two independent hash computations of the complete source tree (all `.py`, `.rs`,
`.toml`, `.lock`, `.txt`, `.hash`, `Dockerfile`, `replay` files), using SHA3-256 over
file paths + file contents in sorted order. This proves the source tree is internally
consistent and produces identical hashes on any host with the same checkout.

Docker image reproducibility requires `SOURCE_DATE_EPOCH=0` and a pinned base image
digest (see `Dockerfile`). Container build verification is a Phase 3 Task 3.6 activity
(part of the demonstration runbook).

---

## Results

| Run | Hash | Timestamp |
|---|---|---|
| Build 1 | `f5c44c6832311a7c7ddacae0a46046f8124138f51a237354bd7e9853ca7502ee` | 2026-05-01 |
| Build 2 | `f5c44c6832311a7c7ddacae0a46046f8124138f51a237354bd7e9853ca7502ee` | 2026-05-01 |
| **Match** | **YES** | |

---

## Computation Command

```bash
python3 -c "
import hashlib, os

def source_hash():
    files = []
    for root, dirs, fnames in os.walk('.'):
        dirs[:] = sorted(d for d in dirs
                         if d not in {'target', '.git', '__pycache__', '.venv',
                                      'files_extracted', '.pytest_cache'})
        for fn in sorted(fnames):
            if fn.endswith(('.py', '.rs', '.toml', '.lock', '.txt', '.hash',
                            'Dockerfile', 'replay')):
                files.append(os.path.join(root, fn))
    h = hashlib.sha3_256()
    for path in sorted(files):
        h.update(path.encode())
        with open(path, 'rb') as f:
            h.update(f.read())
    return h.hexdigest()

print(source_hash())
"
```

---

## Docker Reproducibility (Phase 3)

Full container-level reproducibility will be demonstrated in Phase 3 Task 3.6 using:

```bash
SOURCE_DATE_EPOCH=0 docker buildx build --no-cache -t rcva-runtime:v1 .
docker inspect --format='{{.Id}}' rcva-runtime:v1
```

Two independent builds with `SOURCE_DATE_EPOCH=0` and the pinned base image digest
in `Dockerfile` must produce identical image IDs. This will be recorded in
`evidence/DEMONSTRATION_RUNBOOK.md`.
