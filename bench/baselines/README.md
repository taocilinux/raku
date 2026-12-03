# Bench baselines

Saved per-device baselines `bench/baselines/<device>.json`, e.g.
`vm-llvmpipe.json` (mobile VM head 828x1792@2, T0; design §6.10 GM1
`bench/baselines/vm-llvmpipe.json`). Schema = `raku-core::bench::Baseline`
(JSON): `{ device, generated_unix_ns, scenarios: { <name>: Summary }, tolerance }`.

Create (3-run median of p95 per scenario) on a host that ran all scenarios:

```sh
raku-bench baseline save --device vm-llvmpipe \
  --runs run1/frames.jsonl,run2/frames.jsonl,run3/frames.jsonl \
  --out bench/baselines/vm-llvmpipe.json
```

Gate against it: `scripts/bench/gate.sh --runs ... --baseline
bench/baselines/vm-llvmpipe.json --tolerance 0.10`.

**No measured baseline is shipped.** Nothing here is a performance claim;
rule "no claim without a run". `vm-llvmpipe.json` must be produced on the
external mobile VM (`docs/external/mobile-vm.md`, `docs/external/bench.md`);
that acceptance artifact is tracked as external in `docs/PROGRESS.md`.
