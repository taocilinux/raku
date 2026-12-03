# External spec: `bench.rs` + `scripts/bench/*` + mobile VM gate

Source: `docs/design.md` §6.10, §8 GM1, GM9; `docs/external/mobile-vm.md`.
**External part:** `glaze-compositor` `src/bench.rs`, `bench/scenarios/*.toml`,
`scripts/bench/run-vm.sh`, `scripts/bench/ci-gate.sh`, `glaze-touch::synth`.
**In-repo part (already implemented + tested here):** `raku-core::bench`
(schema, stats, idle check, 3-run median-of-p95, baseline, regression,
noisy-host, kbd budget), `crates/raku-bench` CLI (`raku-bench`),
`scripts/bench/summarize.sh`, `scripts/bench/gate.sh`, canonical
`bench/scenarios/*.toml`, `bench/baselines/` dir. `scripts/bench/summarize.py`
in §6.10 ≡ `scripts/bench/summarize.sh`; `gate.py` ≡ `gate.sh`.

## Trace mode (`bench.rs`, external)

`glaze-compositor --bench SCENARIO --bench-out frames.jsonl [--scenario-args ...]`;
in-process **synthetic touch injection**, deterministic, `glaze-touch::synth`
tracks; no wall-clock; no network; writes JSONL; also `bench/scenarios/*.toml`.
`SCENARIO` = `home-flick|open-close|switcher-scrub|deck-pull|search-type|
kbd-type|rotate|idle-60s` (`raku-core::bench::Scenario`, names stable).
Output also collects scheduler **wakeups** per PID + total duration so
`--wakeups N` can be attached (`docs/external/frame-sched.md`).

## Per-frame record (`raku-core::bench::FrameRecord`, EXACT schema §6.10)

One JSON object per line (JSONL); `frames.jsonl`:

```json
{"seq":0,"scene":"home-flick","target_vblank_ns":0,"render_start_ns":0,
 "cpu_ms":0.0,"gpu_ms":0.0,"presented_ns":0,"missed":false,
 "damage_px":0,"scanout":false,"tier":"T0"}
```

- `seq`: monotonic frame number.
- `scene`: scenario name; minute tick `"<scenario>:minute-tick"`.
- `target_vblank_ns`, `render_start_ns`, `presented_ns`: CLOCK_MONOTONIC ns
  (`docs/external/wp-presentation.md`).
- `cpu_ms`,`gpu_ms`: render time (`docs/external/frame-sched.md`).
- `missed`: deadline missed.
- `damage_px`: damage area px.
- `scanout`: direct scanout used (GM9; false on VM).
- `tier`: `T0|T1|T2|paper` (`docs/design.md` §1.2; VM T0).

Parsing/validation = `raku_core::bench::parse_frames_jsonl` (unknown extra
fields rejected; blank lines skipped; line-numbered errors).

## Scenarios (`bench/scenarios/*.toml`, `raku-core::bench::Scenario`)

Canonical files shipped in this repo at `bench/scenarios/`. Schema
(`raku-core::bench::ScenarioFile`, validated; `raku-bench scenario-check`):

```toml
name = "home-flick"        # known scenario
description = "..."
actions = 20               # override; defaults per scenario
apps = 3                   # open-close
duration_s = 60            # idle-60s
track = "home-flick"       # glaze-touch::synth track (external)
balloon = true             # kbd-type key balloon
```

Defaults (§6.10 table): `home-flick` 20 page flicks; `open-close` 20 cycles
× 3 apps; `switcher-scrub`; `deck-pull`; `search-type` 40 keys; `kbd-type`
100 keys balloon on; `rotate` 10; `idle-60s` 60 s.

## Scripts

External in `glaze-compositor`:

- `scripts/bench/run-vm.sh SCENARIO` — sync, run on tty2 via M4 rig
  (`docs/external/mobile-vm.md`), fetch `frames.jsonl`, run summarize +
  gate. (Set `BENCH_RUNNER` on `ci-gate.sh` to plug it in.)
In-repo here:
- `scripts/bench/summarize.sh FILE [--scenario N] [--wakeups N]` →
  `raku-bench summarize`.
- `scripts/bench/gate.sh --runs A[,B,C...] [--scenario N]... [--baseline F]
  [--tolerance 0.10] [--host-load X] [--kbd-preedit-p95-ms X]` →
  `raku-bench gate`.
- `scripts/bench/ci-gate.sh [--scenario NAME]... [--baseline FILE]
  [--tolerance 0.10] [--out-dir DIR] [--kbd-preedit-p95-ms X]` — VM gate:
  noisy-host abort, **3 runs, median**, runs external
  `glaze-compositor --bench` (`GLAZE_COMPOSITOR`; external
  `docs/external/mobile-vm.md`; `BENCH_RUNNER` to use external
  `run-vm.sh`; `NOISY_LOAD` default 2; **exit 2** noisy host). Requires
  external compositor + mobile VM; logic complete, not runnable in this
  repo without those.
- `raku-bench baseline save --device NAME --runs A[,B,C...]
  [--tolerance 0.10] [--unix-ns N] [--out FILE]`.

## Metrics (`raku-core::bench`, exact definitions)

- frame time = `cpu_ms + gpu_ms`; **percentile nearest-rank**;
  p50/p95/p99/max; empty → 0.
- **jank %** = `missed/frames`.
- **longest stall** = max gap between consecutive `presented_ns`.
- scanout % = `scanout/frames`; damage total; after-settle + minute ticks.
- **idle-60s**: renders 0 frames after first 1 s (± minute tick)
  (`IDLE_SETTLE_NS`=1s; `MINUTE_TICK_SCENE_SUFFIX`; `CLOCK_DAMAGE_PX_MAX`
  =1200; `MINUTE_TICK_NS`=60s).
- **key-press → preedit** p95 ≤ **30 ms** (`KBD_KEY_TO_PREEDIT_BUDGET_MS`;
  `--kbd-preedit-p95-ms`; GM5 producer external).
- **wakeups** passthrough + `docs/external/frame-sched.md` budget.

## Gate (`raku-core::bench::check_gate` / `check_gate_runs`)

- **3 runs, median of p95** (`GATE_RUNS`=3; `median_of_p95`;
  `reduce_runs`; 1–3 runs accepted, documented as 3).
- **p95 ≤ 16.6 ms** every interactive scenario (`FRAME_P95_BUDGET_MS`;
  inclusive boundary); idle-60s exempt, uses 0-frames rule.
- **jank ≤ 5 %** (`JANK_MAX_FRACTION`).
- **idle-60s renders 0 frames** after first 1 s ± minute tick.
- **key-press→preedit ≤ 30 ms**.
- **p95 regression ≤ tolerance vs baseline** (`DEFAULT_TOLERANCE`=0.10;
  `gate --tolerance`; inclusive); missing scenario in current runs fails;
  scenario filter `--scenario`.
- **noisy host abort**: host 1-min load avg **> 2** → **exit 2**, results
  discarded, checked first (`NOISY_HOST_LOAD_AVG`; `--host-load`;
  `ci-gate.sh` reads host load itself externally).
- **exit codes**: 0 pass / 1 fail / 2 noisy host / 64 usage / 65 data.

## VM gate (`scripts/bench/ci-gate.sh`, external; mobile VM `docs/external/mobile-vm.md`)

- **mobile VM head 828x1792@2 (414x896 pt)**, `virtio-gpu-pci`, no virgl,
  llvmpipe; **T0 tier** (paper; O1 default; `docs/design.md` §1.2 G3);
  idle… `docs/design.md` §6.10 exact `VM_*` in `raku-core::bench`
  (`VM_HEAD_WIDTH_PX=828`, `VM_HEAD_HEIGHT_PX=1792`, `VM_HEAD_SCALE=2`).
- run every scenario **3 times, median of p95**; all checks above;
  **noisy host abort exit 2** when host load avg > 2.
- **Pass criteria** (§6.10): p95 ≤ 16.6 ms every interactive scenario;
  jank ≤ 5 %; idle-60s 0 frames after 1 s ± minute tick; key→preedit
  ≤ 30 ms; p95 regression ≤ 10 % vs baseline; wakeups §6.8.
- **Baseline**: `bench/baselines/vm-llvmpipe.json`
  (`raku-core::bench::VM_LLVMPIPE_BASELINE`; `raku-bench baseline save
  --device vm-llvmpipe ... --out bench/baselines/vm-llvmpipe.json`).
  **GM1 acceptance artifact.** Not shipped in this repo (no claim without
  a run); `bench/baselines/README.md`. 

## GM1 acceptance (what "done" needs, external)

1. `glaze-compositor --bench idle-60s` → `raku-bench gate ...`:
   **idle-60s renders 0 frames** after first 1 s ± minute tick.
2. touch reaches GTK4 app (`docs/external/convergence-p0-p3.md` P2,
   `WAYLAND_DEBUG` `wl_touch.down`).
3. `wp_presentation` (`docs/external/wp-presentation.md`).
4. `frame_sched.rs` (`docs/external/frame-sched.md`).
5. `bench.rs` + scenarios + `run-vm.sh` + `ci-gate.sh` (external);
   in-repo `raku-bench` + `scripts/bench/*` (done).
6. first VM baseline saved `bench/baselines/vm-llvmpipe.json` on mobile
   VM 828x1792@2 T0.

## Evidence

Logs + summaries `docs/screens/mobile/bench/`, gate output in
`PROJECT_STATUS.md`, **no claim without a run**. Device gates (p99 ≤16.6,
GPU p95 ≤6 ms, scanout ≥95 % video, Pi5) GM9. Not produced in this repo.

## Not verifiable in this repository

No Wayland compositor, no VM, no GTK4 on this host; `glaze-compositor`
untouched per rules.
