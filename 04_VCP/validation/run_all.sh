#!/usr/bin/env bash
# VCP v0.2.0 Production Validation Suite — Master Runner
# Usage: bash run_all.sh [--html] [--verbose]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

HTML_FLAG=""
VERBOSE_FLAG=""
for arg in "$@"; do
    case "$arg" in
        --html)   HTML_FLAG="--html=reports/validation_report.html" ;;
        --verbose|-v) VERBOSE_FLAG="-v" ;;
    esac
done

SCENARIOS=(
    scenario_01_model_substitution
    scenario_02_eu_ai_act_compliance
    scenario_03_multi_agent_delegation
    scenario_04_adversarial_attacks
    scenario_05_gpu_inference
    scenario_06_scale_stress
    scenario_07_cross_hardware
    scenario_08_wire_protocol
    scenario_09_temporal_ordering
    scenario_10_physics_verification
    scenario_11_compliance_frameworks
    scenario_12_escalation_pipeline
    benchmarks
)

TOTAL=0
PASSED=0
FAILED=0
SKIPPED=0

echo "================================================================"
echo "  VCP v0.2.0 Production Validation Suite"
echo "  $(date -u '+%Y-%m-%d %H:%M:%S UTC')"
echo "================================================================"
echo ""

for scenario in "${SCENARIOS[@]}"; do
    if [ ! -d "$scenario" ]; then
        echo "  SKIP  $scenario (directory not found)"
        SKIPPED=$((SKIPPED + 1))
        continue
    fi

    TOTAL=$((TOTAL + 1))
    echo -n "  RUN   $scenario ... "

    if python -m pytest "$scenario/" $VERBOSE_FLAG --timeout=120 -q 2>&1 | tail -1; then
        PASSED=$((PASSED + 1))
    else
        FAILED=$((FAILED + 1))
        echo "  FAIL"
    fi
done

echo ""
echo "================================================================"
echo "  Results: $PASSED passed, $FAILED failed, $SKIPPED skipped / $TOTAL total"
echo "================================================================"

if [ -n "$HTML_FLAG" ]; then
    echo ""
    echo "Generating HTML report..."
    python -m pytest . $VERBOSE_FLAG --timeout=120 $HTML_FLAG -q 2>&1 || true
    echo "Report written to reports/validation_report.html"
fi

exit $FAILED
