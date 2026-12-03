#!/bin/sh
# scripts/bench/ci-gate.sh — mobile-VM frame-time gate (design 6.10, GM1).
#
# 3 runs per scenario, median of p95, p95<=16.6ms, jank<=5%, idle-60s
# renders 0 frames (±minute tick), key->preedit<=30ms, p95 regression<=10%
# vs baseline; aborts exit 2 ("noisy host") when host load avg > 2.
#
# Requires glaze-compositor (EXTERNAL; docs/external/bench.md):
#   `glaze-compositor --bench SCENARIO --bench-out frames.jsonl`
# on a mobile VM head 828x1792@2, T0 (docs/external/mobile-vm.md).
# run-vm.sh sync/run/fetch is external; set BENCH_RUNNER to plug it in,
# default runs glaze-compositor locally on this host.
#
# Usage:
#   scripts/bench/ci-gate.sh [--scenario NAME]... [--baseline FILE]
#       [--tolerance 0.10] [--out-dir DIR] [--kbd-preedit-p95-ms X]
#
# Env:
#   GLAZE_COMPOSITOR   compositor binary (default glaze-compositor in PATH)
#   BENCH_RUNNER       external runner script (e.g. scripts/bench/run-vm.sh)
#   BENCH_SCENARIOS    scenario dir (default <root>/bench/scenarios)
#   NOISY_LOAD         noisy-host load threshold (default 2; design fixed)
#   SCENARIO           extra scenario name when no --scenario given
#
# Exit: 0 pass / 1 fail / 2 noisy host / 64 usage / 65 data.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
COMPOSITOR=${GLAZE_COMPOSITOR:-glaze-compositor}
SCENARIO_DIR=${BENCH_SCENARIOS:-$ROOT/bench/scenarios}
OUT_DIR=
BASELINE=
TOLERANCE=0.10
KBD_PREEDIT=
GATE_RUNS=3
NOISY_LOAD=${NOISY_LOAD:-2}
SCENARIOS=

while [ $# -gt 0 ]; do
    case $1 in
        --scenario) SCENARIOS="$SCENARIOS $2"; shift 2 ;;
        --baseline) BASELINE=$2; shift 2 ;;
        --tolerance) TOLERANCE=$2; shift 2 ;;
        --out-dir) OUT_DIR=$2; shift 2 ;;
        --kbd-preedit-p95-ms) KBD_PREEDIT=$2; shift 2 ;;
        -h|--help) sed -n '2,30p' "$0"; exit 0 ;;
        *) echo "unknown arg: $1" >&2; exit 64 ;;
    esac
done

# noisy host abort (1-min load avg > 2)
if [ -r /proc/loadavg ]; then
    LOAD=$(cut -d' ' -f1 /proc/loadavg)
elif command -v sysctl >/dev/null 2>&1; then
    LOAD=$(sysctl -n vm.loadavg 2>/dev/null | tr -d '{}' | awk '{print $1}')
else
    LOAD=0
fi
if [ -n "${LOAD:-}" ] && awk -v l="$LOAD" -v n="$NOISY_LOAD" 'BEGIN{exit !(l>n)}'; then
    echo "noisy host: load avg $LOAD > $NOISY_LOAD" >&2
    exit 2
fi

if [ -z "$SCENARIOS" ]; then
    if [ -n "${SCENARIO:-}" ]; then
        SCENARIOS=$SCENARIO
    else
        # all canonical scenarios
        SCENARIOS=$(ls "$SCENARIO_DIR"/*.toml 2>/dev/null | while read -r f; do basename "$f" .toml; done | tr '\n' ' ')
    fi
fi

if [ -z "${BENCH_RUNNER:-}" ]; then
    command -v "$COMPOSITOR" >/dev/null 2>&1 || {
        echo "glaze-compositor not found: $COMPOSITOR" >&2
        echo "see docs/external/bench.md (external; set GLAZE_COMPOSITOR or BENCH_RUNNER)" >&2
        exit 65
    }
fi

OUT_DIR=${OUT_DIR:-$(mktemp -d)}
mkdir -p "$OUT_DIR"

if command -v raku-bench >/dev/null 2>&1; then
    BENCH=raku-bench
else
    BENCH=
fi
bench() {
    if [ -n "$BENCH" ]; then
        "$BENCH" "$@"
    else
        cargo run --quiet --release -p raku-bench --manifest-path "$ROOT/Cargo.toml" -- "$@"
    fi
}

for scenario in $SCENARIOS; do
    # scenario name from TOML stem; canonical file passed to compositor
    scen_file=$SCENARIO_DIR/$scenario.toml
    run=1
    while [ $run -le $GATE_RUNS ]; do
        out="$OUT_DIR/$scenario.run$run.frames.jsonl"
        if [ -n "${BENCH_RUNNER:-}" ]; then
            "$BENCH_RUNNER" "$scenario" "$out" "$scen_file"
        else
            "$COMPOSITOR" --bench "$scenario" --bench-out "$out" ${scen_file:+--scenario-file "$scen_file"}
        fi
        run=$((run + 1))
    done
done

# assemble per-scenario 3-run lists and gate once per scenario... gate all:
runs_list=
for scenario in $SCENARIOS; do
    run=1
    while [ $run -le $GATE_RUNS ]; do
        runs_list="$runs_list,$OUT_DIR/$scenario.run$run.frames.jsonl"
        run=$((run + 1))
    done
done
runs_list=${runs_list#,}

set +e
# shellcheck disable=SC2086
bench gate --runs "$runs_list" --tolerance "$TOLERANCE" \
    ${BASELINE:+--baseline "$BASELINE"} \
    ${KBD_PREEDIT:+--kbd-preedit-p95-ms "$KBD_PREEDIT"} \
    $(for s in $SCENARIOS; do printf -- '--scenario %s ' "$s"; done)
code=$?
set -e
echo "ci-gate: exit $code (evidence in $OUT_DIR)" >&2
exit $code
