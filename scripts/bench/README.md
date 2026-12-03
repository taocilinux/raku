# scripts/bench

Frame-time gate tooling (design §6.10, GM1). Portable logic lives in
`raku-core::bench`; these are thin shell wrappers over `crates/raku-bench`.

- `summarize.sh FILE [--scenario NAME] [--wakeups N]` — p50/p95/p99, jank %,
  longest stall, scanout %, damage, idle-60s zero-frames. JSON out.
- `gate.sh --runs A[,B,C...] [--scenario NAME]... [--baseline FILE]
  [--tolerance 0.10] [--host-load X] [--kbd-preedit-p95-ms X]` —
  3-run median-of-p95 gate. Exit 0/1/2/64/65.

The compositor side is external: `glaze-compositor --bench SCENARIO
--bench-out frames.jsonl`, `scripts/bench/run-vm.sh`, `ci-gate.sh`,
`bench/scenarios/*.toml` in the glaze-compositor repo — see
`docs/external/bench.md`. This repo ships canonical scenario TOMLs in
`bench/scenarios/` and baselines in `bench/baselines/`
(`raku-bench baseline save ...`); no measured baseline is shipped.
