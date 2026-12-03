# External spec: GM9 Device hardening

Source: `docs/design.md` §6.1–6.10 (esp §6.3, §6.7, §6.8), §7.3, §9,
convergence P7; GM9 row. **External — `glaze-compositor`, Taoci, Smithay
0.7, DRM, `wp_*`, `ext_*`, `glaze-session`, hardware H1/H2a, real
device; not implemented in this repository.** Portable `raku-core::sched`
(GM1), `raku-core::bench` (GM1 `raku-bench`, `docs/external/bench.md`),
`raku-core::power`, `raku-core::material`, `nav` tested. **No claim
without a run** on hardware + VM. Raku stays `glaze`-free.

GM9 in-repo (this repository, tested): `raku-core::sched`
(`DeadlineScheduler`, `IdleTracker`, `render_start`, `is_missed`),
`raku-core::bench` + `raku-bench`, `raku-core::power` (§6.8 policy +
wakeup + cadence + scanout consts + `ContentType` + `Thermal` +
`max_hz` + `adjust_tier` GM6), `material::GpuTier`, `motion`,
`nav` PID-stable, `ember`, `docs/external/frame-sched.md`,
`wp-presentation.md`, `bench.md`. Everything below external.

## 1. Direct scanout (`glaze-compositor`, §6.3)

- Handheld fullscreen app opaque dmabuf → **primary plane**, no
  composition; `DrmCompositor` plane assignment; **`FrameFlags::ALLOW_
  PRIMARY_PLANE_SCANOUT | ALLOW_OVERLAY_PLANE_SCANOUT`** **(verify
  Smithay 0.7 names)**; `raku-core::power` strings.
- Status bar + home indicator on **overlay plane** or **auto-hide 3 s**
  fullscreen / `wp_content_type_v1` `video|game`; touch bottom shows
  (`HOME_INDICATOR_AUTOHIDE_S=3`); `wp_content_type_v1`.
- **`linux-dmabuf` v4 feedback scanout tranche**; clients allocate
  plane-compatible modifiers; **`wp_linux_drm_syncobj_v1` explicit sync
  (verify Smithay 0.7)** on Mali/Adreno; implicit-sync fallback.
- Not VM (shm, no planes); metric **`scanout_frames/frames`**.
- **GM9 acceptance**: **H2a fullscreen video ≥95 % scanout frames**
  (`SCANOUT_TARGET_FRAC=0.95`; `scanout_fraction`); **Pi5 1080p T2**
  etc. Hardware. Not verifiable in this repository.

## 2. 90/120 Hz, VRR, video cadence (§6.1, §6.8)

- `wp_presentation` + vblank `docs/external/wp-presentation.md`.
- GPU tier max Hz 60/90/120; `raku-core::material::GpuTier::max_hz`;
  **VRR `VRR_ENABLED`**; video `wp_content_type_v1` video or steady
  cadence 24/25/30/50/60 → **VRR multiple of cadence** else **nearest
  fixed ≥ cadence** (`power::video_refresh_hz`, `VIDEO_CADENCES_HZ`);
  `ContentType`. **Low power/thermal `warm` cap 60**, material demote
  one (`material::adjust_tier`, `power::max_hz`), **Ember seconds off**.
- Frame pacing `docs/external/frame-sched.md` (`frame_sched.rs`,
  `DeadlineScheduler`, `IdleTracker`); `wp_presentation`.
- `wp_content_type_v1`. `zwp_idle_inhibit_manager_v1`. 

## 3. PSR + idle no-render (§6.8, `docs/external/frame-sched.md`)

- Idle nothing changing → **no render no flips; PSR**; clock **1/min
  ~60x20**; screen off no client callbacks; `ext-idle-notify-v1`
  **screen-off timer** + `zwp_idle_inhibit_manager_v1` video inhibit;
  **hidden/occluded `xdg suspended` frame callbacks ≤1 Hz**; shell
  under fullscreen stops animations; `power::RenderPolicy` +
  `should_render` + `frame_callbacks`. `sched::IdleTracker`.
- **Wakeup budget screen on idle**: compositor **≤2/s**, `raku`
  **≤1/min**, `glaze-service` **≤2/s** (poll **500 ms**); `perf stat
  -e sched:sched_wakeup`. `power`. **GM1 `idle-60s` renders 0** + **GM9
  idle wakeups §6.8** measured. External.

## 4. Explicit sync + frame scheduler details (`docs/external/frame-sched.md`, `wp-presentation.md`)

- `wp_presentation` serving + vblank feedback; render deadline `start =
  next_vblank − (EMA p95 CPU+GPU +1ms)`; missed→render once +`missed`;
  animations target presentation time; `wp_linux_drm_syncobj_v1`;
  GPU `GL_EXT_disjoint_timer_query`(verify)/fence; damage tracking
  §6.2; atlas/pools §6.5; no full damage. `sched`. `frame-sched.md`.
- `docs/external/frame-sched.md`, `docs/external/wp-presentation.md`.

## 5. Bench harness (GM1 `raku-bench`, `docs/external/bench.md`, `mobile-vm.md`)

- `glaze-compositor --bench`; `frames.jsonl`; scenarios; `raku-bench`
  `gate`/`baseline`; VM `ci-gate.sh`; **GM9 `idle-60s`, `open-close`,
  `rotate`, `scanout`, wakeup, `kbd-type`**, `wp_presentation`; `docs/
  external/bench.md`, `mobile-vm.md`. `bench/baselines/`. No baseline
  without a run.

## 6. Battery soak + hardware (external; §9, convergence P7, hardware)

- **GM9 acceptance**: H2a (Adreno 630 1080x2280@60) **scanout≥95**;
  **idle wakeups §6.8**; **1 h screen-on idle battery drop measured +
  recorded** (`BATTERY_SOAK_HOURS=1`); **50 dock/undock cycles
  (`DOCK_UNDOCK_CYCLES=50`, convergence P7) with Raku handheld shell,
  all PIDs stable**; H1 x86 iGPU, H2a OnePlus 6, Pi5; real-device
  hardware testing H1/H2a. **GM8→GM9.** Not verifiable in this
  repository.
- Low power `power-profiles-daemon`, `iio-sensor-proxy`, UPower
  (`widget` battery; `deck` LowPower), `ext-idle`/`zwp-idle-inhibit`,
  PSR, `iio`. 

## GM9 external acceptance (no claim without a run)

H2a + VM + real device + 1 h soak + 50 dock/undock + scanout + idle
wakeups + `docs/external/bench.md`, `mobile-vm.md`, evidence
`docs/screens/`, `PROJECT_STATUS.md`. In-repo portable + tests are
ready; **not runnable in this repository.**
