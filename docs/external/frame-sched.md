# External spec: `frame_sched.rs` (glaze-compositor)

Source: `docs/design.md` §6.6, §6.7, §6.8; GM1. **External — new module
`glaze-compositor/src/frame_sched.rs`.** Replaces render-right-after-vblank.
The **portable arithmetic** (`p95` window + EMA, `start = next_vblank −
(p95 + margin)`, `missed`, idle→no-render tracker) is implemented +
unit-tested in this repository as `raku-core::sched`
(`DeadlineScheduler`, `IdleTracker`, `SAFETY_MARGIN_MS`=1.0); `frame_sched.rs` (external) owns vblank/GPU and should match
those exact semantics.

## Render-deadline scheduling (§6.7)

- `start = next_vblank − (EMA p95 of CPU+GPU render time + 1.0 ms)`.
- `p95` estimate per output, EMA-smoothed; seed conservatively; bounded;
  resets on mode/output change. `target_vblank_ns` passed downstream =
  `next_vblank` (§6.10 `FrameRecord.target_vblank_ns`).
- **Missed deadline**: render at once anyway; count `missed`; never drop a
  gesture frame; `missed` in `frames.jsonl`.
- **Target presentation time**: animations step from the **target
  presentation time** of the frame being rendered (not wall clock at render
  start); dropped frames skip ahead, never slow down; existing
  `anim::Tween`/springs; compositor-side springs `(response s, damping
  ratio ζ)`; shell-driven transforms via `glaze_shell_v1.animate_surface`
  (`docs/external/glaze-shell-v1.md`); GTK only redraws content.
- **GPU time**: `GL_EXT_disjoint_timer_query` where Mesa exposes it
  (freedreno/panfrost/v3d (verify Smithay 0.7)); else CPU fence-wait time;
  `gpu_ms=0` if unmeasurable (`docs/external/wp-presentation.md`).
- **Gestures**: `glaze-touch` updates transforms in the same loop
  iteration as the touch event; touch resampling per `docs/external/glaze-touch.md`.
- **Ordered connection**: `glaze_shell_v1` on the same Wayland connection,
  ordered with commits (§7.3); control socket only for tooling/tests;
  anything per-frame uses `glaze_shell_v1`.

## Idle → no render, no flips (§6.8 `docs/design.md` GM1 `idle-60s`)

- Nothing changing → **no render, no flips**; PSR where driver offers it
  (GM9); outputs with no damage skipped.
- **Damage tracking** per output; minimal damage; `damage_px` in records.
- **Clock only**: 1 render/min, ~60x20 pt damage
  (`raku-core::bench::CLOCK_DAMAGE_PX_MAX` = 1200; §6.8); such a frame is
  labelled `scene = "<scenario>:minute-tick"`
  (`raku-core::bench::MINUTE_TICK_SCENE_SUFFIX`; `docs/external/bench.md`)
  so the gate allows ± minute tick; `idle-60s` renders **0 frames after
  first 1 s** (`raku-core::bench::IDLE_SETTLE_NS`); `Clock only` row §6.8.
- **Frame-rate scaling** (§6.8 table):
  - Idle nothing changing: no render, no flips; PSR.
  - Clock only: 1 render/min, ~60x20 pt damage.
  - Gesture/scroll/animation: max refresh (≤ 120 Hz).
  - Video (`wp_content_type_v1` video or steady client cadence
    24/25/30/50/60; `wp_content_type_v1` — add; `docs/design.md` §7.3):
    VRR `VRR_ENABLED` to a multiple of cadence, else nearest fixed mode
    ≥ cadence; scanout targets GM9.
  - Low power / thermal `warm`: cap 60 Hz, demote one material tier, Ember
    seconds off (GM6/GM4; not GM1).
  - **Screen off**: no render, no frame callbacks to any client
    (`docs/external/wp-presentation.md`); Live task timers via kernel
    timers in `glaze-service`, not shell wakeups (GM4; not GM1).
- **Occlusion**: hidden/fully occluded clients get xdg `suspended`
  (convergence §3; P6) + frame callbacks ≤ 1 Hz; shell under fullscreen
  app stops own animations. Not required for GM1 but frame_sched must not
  wake hidden outputs.
- **Wakeup budget** (§6.8; measured `perf stat -e sched:sched_wakeup`
  per PID over 60 s; `raku-bench summarize --wakeups`; idle-60s +
  `docs/external/bench.md`): compositor ≤ 2 wakeups/s, `raku` ≤ 1/min,
  `glaze-service` ≤ 2/s; screen-off idle renders 0. `idle-60s` rendered
  frames 0 **and** wakeups within budget are separate checks.

## Bench integration

Every rendered frame emits `raku-core::bench::FrameRecord`
(`docs/external/bench.md`); `missed` from this scheduler; `scanout` GM9;
`tier` materials GM6. `docs/external/wp-presentation.md` supplies
timestamps.

## Out of GM1 scope (named, not required)

direct scanout, `wp_linux_drm_syncobj_v1`, `wp_content_type_v1`, VRR,
90/120 Hz, PSR hardware path, `ext_idle_notify_v1`,
`zwp_idle_inhibit_manager_v1`, `memory.pressure` PSI — GM9 (`docs/design.md`
§7.3, §8). Frame scheduling must not preclude them.
