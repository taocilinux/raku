#!/bin/sh
# Frame-time gate (design 6.10). Summarises N runs (3-run median of p95),
# checks p95 <= 16.6 ms, jank <= 5 %, idle-60s renders 0 frames (± minute
# tick), key-press -> preedit <= 30 ms, p95 regression <= tolerance vs a
# baseline; aborts exit 2 on noisy host (load avg > 2).
#
#   scripts/bench/gate.sh --runs A[,B,C...] [--scenario NAME]...
#       [--baseline bench/baselines/vm-llvmpipe.json] [--tolerance 0.10]
#       [--host-load X] [--kbd-preedit-p95-ms X]
#
# Exit: 0 pass / 1 fail / 2 noisy host / 64 usage / 65 data.
# See docs/external/bench.md.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)

if command -v raku-bench >/dev/null 2>&1; then
    exec raku-bench gate "$@"
fi
exec cargo run --quiet --release -p raku-bench --manifest-path "$ROOT/Cargo.toml" -- gate "$@"
