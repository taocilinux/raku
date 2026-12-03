# Raku progress

Milestones GM0–GM9 from `docs/design.md` §8 (build order: daily-use first,
then iOS-style polish). Status values: **done**, **in progress**, **blocked**,
**external**. *External* means the work has to happen in another repository
(`glaze-compositor`, `glaze-session`, `glaze-touch`, `glaze-design`, `GlazeDE`,
`glaze-service`, Taoci); per the run rules it is not edited here. Precise
specs live under `docs/external/`. GM status reflects what is verifiable in
this repository; external items are listed separately and never claimed done.

Current milestone: **GM1**.

## GM0 — Decisions + portable core — done

Portable `raku-core`, GTK-free, no GlazeDE dependency:

- home layout model + first-fit reflow solver, pages, folders, widget
  placement, versioned `mobile-home.toml` (`layout`)
- Shelf app library: desktop-category mapping + frecency (`shelf`)
- edit-mode (jiggle) state machine (`edit`)
- motion: analytic springs (`open` overshoot 0.5 % ± 0.1, retarget keeps v),
  rubber band, projection (`motion`; tested)
- dynamic colour from wallpaper: OKLab k-means, k = 8, k-means++ fixed seed,
  10 iterations, Taoci warmth, tonal ramp, roles, WCAG AA gate
  (`dynamic`; tested on shipped PNGs + 200 random images)
- own Glaze Glass theme tokens + WCAG contrast (`theme`)
- haptics event enum (`haptics`)
- built-in app logic: apps, navigation, calculator, clock (`apps`, `nav`,
  `calc`, `clock`)
- atomic storage (`store`)

Acceptance in this repo: `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace` all green.

Left / external (not verifiable in this repository):

- **external** ADR-00xx-raku-glass in `glaze` (`glaze-design`
  `ThemeFamily::Glass`, paper-tier default); spec stub at
  `docs/external/adr-00xx-raku-glass.md`.
- **external** ADR for `glaze_shell_v1` in `glaze-protocols`; spec at
  `docs/external/glaze-shell-v1.md`.
- Open decision **O1** (allow blur in Handheld only?): unanswered; default
  **paper tier** per design §10. GM0 acceptance item "user answered O1"
  cannot be satisfied inside this repository.

## GM1 — Compositor prerequisites — in progress

Scope split (`docs/design.md` §8, §6.7, §6.8, §6.10; convergence P0–P3):

In-repo (done in this run, tested):

- `raku-core::bench` — portable benchmark data model and frame-time gate
  (§6.10): per-frame record schema, JSONL parsing, p50/p95/p99 (nearest-rank),
  jank %, longest stall, scanout %, idle-60s "renders 0 frames after first
  1 s ± minute tick" check, 3-run **median of p95**, baseline JSON,
  regression check (default tolerance 0.10), p95 ≤ 16.6 ms for interactive
  scenarios, jank ≤ 5 %, key-press→preedit ≤ 30 ms check, **noisy-host**
  (host load avg > 2) verdict, scenario list (8 scenarios) + scenario TOML
  schema + validation. Unit tests for every piece.
- `crates/raku-bench` — CLI `raku-bench` (`summarize`, `gate`, `baseline
  save`, `scenarios`, `scenario-check`) printing JSON; exit 0 pass / 1 fail /
  2 noisy host / 64 usage.
- `bench/scenarios/*.toml` — canonical scenario definitions (`home-flick`
  20, `open-close` 20×3 apps, `switcher-scrub`, `deck-pull`, `search-type`
  40 keys, `kbd-type` 100 keys + balloon, `rotate` 10, `idle-60s` 60 s).
- `scripts/bench/summarize.sh`, `scripts/bench/gate.sh` — thin wrappers over
  `raku-bench` (replace `scripts/bench/summarize.py` / `gate.py` on the
  compositor side; see `docs/external/bench.md`).
- `scripts/bench/ci-gate.sh` — VM gate pipeline: noisy-host abort (load
  avg > 2 → exit 2), **3 runs median-of-p95**, runs external
  `glaze-compositor --bench` (`GLAZE_COMPOSITOR`, or external
  `scripts/bench/run-vm.sh` via `BENCH_RUNNER`), `--baseline`/`--tolerance`
  /`--kbd-preedit-p95-ms`, scenario filters, evidence dir; needs external
  compositor + mobile VM (see `docs/external/bench.md`,
  `docs/external/mobile-vm.md`); logic complete, not runnable in this
  repository without those.
- `bench/baselines/` — baseline directory; `bench/baselines/README.md`.
  **No `vm-llvmpipe.json` shipped**: no VM baseline has been measured in
  this repository; rule "no claim without a run". Save with
  `raku-bench baseline save --device vm-llvmpipe ...` on the mobile VM
  (spec `docs/external/bench.md`); that is the GM1 acceptance artifact and
  is tracked as external below.

**External** (not editable here; precise specs under `docs/external/`; GM1
acceptance items requiring them cannot be verified in this repository):

- **convergence P0** dual-head VM + hotplug; **P1** output roles; **P2**
  touch + `glaze-touch`; **P3** Handheld policy — `docs/external/convergence-p0-p3.md`.
- **`glaze-touch`** crate (recogniser moved from TilesDE, home bar, velocity
  tracker, resampler/predictor, `synth` tracks) — `docs/external/glaze-touch.md`.
- **`wp_presentation`** — `docs/external/wp-presentation.md`.
  Portable §6.7 render-deadline arithmetic is in-repo `raku-core::sched`
  (`DeadlineScheduler`, `IdleTracker`; tested); external `frame_sched.rs`
  owns vblank/GPU.
- **`frame_sched.rs`** render-deadline scheduling, idle→no render, wakeup
  budget — `docs/external/frame-sched.md`.
- **`bench.rs`** trace mode `glaze-compositor --bench`, `frames.jsonl`,
  scenario runner, `scripts/bench/run-vm.sh`, mobile VM head
  **828x1792@2 (414x896 pt)**, T0 — `docs/external/bench.md`.
  (`scripts/bench/ci-gate.sh` is in-repo; `run-vm.sh` external.)
- **mobile VM** rig (QEMU aarch64, `virtio-multitouch-pci`, QMP hotplug,
  sysfs connector toggle, `qmp screendump`, M4 rig on tty2) —
  `docs/external/mobile-vm.md`.
- **`glaze-session`** `[shell] handheld = "raku" | "tilesde"`, supervise
  `raku` + `glaze-keys`, `[shell]` selection — `docs/external/glaze-session-handheld.md`.
- GM1 acceptance "**idle-60s renders 0 frames**", "**touch reaches a GTK4
  app** (`WAYLAND_DEBUG`)", "**first VM baseline saved in
  `bench/baselines/vm-llvmpipe.json`**" — all require the external items
  above on a glaze-compositor checkout + VM; verified by the commands in
  `docs/external/bench.md`, not runnable in this repository.

Not GTK-related this milestone. **No GTK crate is added in GM1.** When the
`apps/raku` GTK4 + gtk4-layer-shell shell lands (GM2+) and this machine has
no GTK4, it will sit behind a cargo feature that is off by default so the
workspace still builds and tests here; this note stands as the marker. This
host has no `gtk4`/`gtk4-layer-shell` pkg-config entries (checked).

## GM2 — Home + launch — not started

External prerequisites: GM1 externals (Handheld policy, `glaze_shell_v1`,
`xdg_activation_v1`, shared-element open/close in compositor — GM2 needs
`glaze_shell_v1.launch_origin`, see `docs/external/glaze-shell-v1.md`).
In-repo: `apps/raku` GTK4 + gtk4-layer-shell home grid on `raku-core::layout`
(feature-gated `gtk`, off by default if GTK4 is unavailable on the build
host), paper tier. Not implemented in GM1.

## GM3 — Navigation — not started

External: home-bar recogniser + gesture emission (`glaze-touch`,
`glaze_shell_v1.gesture`), switcher, rotation, edge-back policy in
`glaze-compositor`. `raku-core::nav` already models app stack / switcher /
back / gestures (GM0). Not implemented in GM1.

## GM4 — System surfaces — not started

External: `ext-session-lock-v1`, notifications server, real Quick deck
backends (NetworkManager, BlueZ, …), `LiveTasks1` D-Bus (`glaze-service`),
Ember. Not implemented in GM1.

## GM5 — Keyboard — not started

External: `glaze-keys` (`apps/glaze-keys` in `glaze`),
`glaze-keys-core`, `zwp_text_input_v3` / `zwp_input_method_v2` /
`zwp_virtual_keyboard_v1`, key→preedit ≤ 30 ms (GM1's `KBD_PREEDIT_BUDGET_MS`
and `raku-bench` check are ready; producer is external). Not implemented in
GM1.

## GM6 — Materials — not started

External: `glaze_shell_v1.set_material`, compositor blur pipeline, tiers,
microbench, cached wallpaper blur, vibrancy events (`material_luma`);
`glaze-design` Glass tokens; `ext_background_effect_v1`. O1 (blur allowed in
Handheld only) gate. `raku-core::dynamic` + `theme` already provide palette
+ paper fallback. Not implemented in GM1.

## GM7 — Widgets, Shelf, search, edit — not started

External: `Widgets1` (`glaze-service`), `LiveTasks1`, `xdg_activation_v1`.
In-repo ready (GM0): layout, Shelf, frecency, edit FSM; GM1-ready search
merge is `raku-core::shelf`. App shell itself is GM2. Not implemented in
GM1.

## GM8 — Tablet — not started

External: `TabletPolicy`, split/slide-over/floating in `glaze-compositor`,
dock drag entry. `raku-core::layout` already emits tablet grids (GM0).
Not implemented in GM1.

## GM9 — Device hardening — not started

External: direct scanout, 90/120 Hz, VRR, PSR, `wp_linux_drm_syncobj_v1`,
`wp_content_type_v1`, battery soak, `ext_idle_notify_v1`,
`zwp_idle_inhibit_manager_v1`, hardware testing H1/H2a. GM1's
`raku-bench` gate + external bench spec (`docs/external/bench.md`) are the
measurement path; `wp_presentation` spec `docs/external/wp-presentation.md`;
frame policy `docs/external/frame-sched.md`. Portable §6.7 arithmetic
(`raku-core::sched`, GM1) + external `frame_sched.rs`. GM9 features not implemented in this run.
