#!/bin/sh
# Summarise a frames.jsonl bench log: p50/p95/p99, jank %, longest stall,
# scanout %, damage, idle-60s zero-frame check (design 6.10).
#
#   scripts/bench/summarize.sh FILE [--scenario NAME] [--wakeups N]
#
# Output JSON. See docs/external/bench.md and `raku-bench summarize --help`.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)

if command -v raku-bench >/dev/null 2>&1; then
    exec raku-bench summarize "$@"
fi
exec cargo run --quiet --release -p raku-bench --manifest-path "$ROOT/Cargo.toml" -- summarize "$@"
