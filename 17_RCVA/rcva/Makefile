.PHONY: build test test-rust test-python test-determinism-eliminable \
        test-schema test-chain ci-full clean

PYTHON := python3
PYTEST  := $(PYTHON) -m pytest

# ─────────────────────────────────────────────
#  Build
# ─────────────────────────────────────────────

build:
	cargo build --release 2>&1

# ─────────────────────────────────────────────
#  Test
# ─────────────────────────────────────────────

test: test-rust test-python

test-rust:
	cargo test 2>&1

test-python:
	$(PYTEST) tests/ -v 2>&1

test-schema:
	$(PYTEST) tests/schema/ -v 2>&1

test-chain:
	$(PYTEST) tests/chain/ -v 2>&1

test-determinism-eliminable:
	$(PYTEST) tests/determinism/ -v 2>&1

# ─────────────────────────────────────────────
#  CI — full suite for gate checks
# ─────────────────────────────────────────────

ci-full: build test
	@echo "ci-full: all green"

# ─────────────────────────────────────────────
#  Verification scripts
# ─────────────────────────────────────────────

determinism-check:
	./scripts/determinism_check.sh

# ─────────────────────────────────────────────
#  Housekeeping
# ─────────────────────────────────────────────

clean:
	cargo clean
	find . -name '__pycache__' -type d -exec rm -rf {} + 2>/dev/null || true
	find . -name '*.pyc' -delete 2>/dev/null || true
