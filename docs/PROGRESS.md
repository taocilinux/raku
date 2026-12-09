# Raku progress

Milestones GM0–GM9 from `docs/design.md` §8 (build order: daily-use first,
then iOS-style polish). Status values: **done**, **in progress**, **blocked**,
**external**. *External* means the work has to happen in another repository
(`glaze-compositor`, `glaze-session`, `glaze-touch`, `glaze-design`, `GlazeDE`,
`glaze-service`, Taoci); per the run rules it is not edited here. Precise
specs live under `docs/external/`. GM status reflects what is verifiable in
this repository; external items are listed separately and never claimed done.

Current milestone: **GM9** (all milestones GM0–GM9 done in-repo; external tracked per milestone).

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

## GM1 — Compositor prerequisites — done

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

## GM2 — Home + launch — done

In-repo (this run, tested):

- **`apps/raku`** new crate + workspace member. GTK4 + gtk4-layer-shell
  shell app; `apps/raku` name per `docs/design.md` §7.1. Cargo feature
  **`gtk`, off by default** — this host has no `gtk4` /
  `gtk4-layer-shell-0` pkg-config entries (checked); workspace still
  builds/tests. `--features gtk` builds the shell on a GTK4 host
  (cached bindings; system libs needed for link/run; see above).
- `apps/raku::gtk_app` (feature `gtk`): layer-shell **background** home
  surface, paper tier (`raku-core::theme::Palette::glass`, CSS),
  **home grid** + **pages** (kinetic manual 1:1 drag + portable snap,
  rubber-clamped; trailing Shelf slot), **dock**, **folders** (3x3
  preview + popover, persisted `Layout`), icon rendering (theme icons +
  plates), search pill, **launch** (`raku_core::apps::launch`; external
  `glaze_shell_v1.launch_origin` + `xdg_activation_v1` hook documented
  external, not wired — no compositor here). **Compile-verified** with
  `cargo check`/`clippy -D warnings` against cached `gtk4` 0.11.5 +
  `gtk4-layer-shell` 0.8.1 using stub pkg-config files (this host has no
  system GTK4); **not linked or run** (no GTK4 libraries / Wayland here);
  portable logic is in `raku-core`.
- `raku-core::desktop` (GM2 portable logic, unit tested): freedesktop
  **desktop-entry** parsing (`[Desktop Entry]`, locale `Name[xx]`,
  escapes, `;` lists, unknown keys, `X-Glaze-*`, `X-Glaze-SplashColor`,
  `X-Glaze-EdgeBack`, `Hidden`/`NoDisplay`/`OnlyShowIn`/`NotShowIn`/
  `TryExec`/`DBusActivatable`/`Terminal`), **`Exec` field-code expansion**
  (`%f %F %u %U %% %i %c %k`, deprecated removal, quoting), **application
  registry scan** (XDG dirs precedence, `Hidden` masking, nested ids,
  deterministic sort, `applications_dirs`, `desktop_file_id`), Shelf
  categorisation linkage, app search, `desktop_only`.
- `raku-core::apps::{Launch, LaunchOutcome, resolve_launch,
  launch_for_entry, launch, spawn}` (tested): built-in vs external vs
  D-Bus-activatable resolution; argv spawn; **no kill on close; child
  PID returned** (GM2 "app PID survives 20 open/close cycles" — the
  shell side; compositor side external).
- `raku-core::layout` additions (tested): `Rect`, `cell_rect`,
  `icon_rect`, `page_count`, `page_items`, `launch_rect` +
  `LAUNCH_CORNER_RATIO = 0.225`, dock pin/unpin/toggle + capacity,
  `seed_default`, `mobile_home_path`, page-dot consts.
- `raku-core::layout` (this run, tested): `folder_preview(folder_id,
  max)` + `folder(id)` lookup, `FOLDER_PREVIEW_COLS` = 3 /
  `FOLDER_PREVIEW_MAX` = 9 (3x3 tile, reuses `Folder::preview` +
  `FOLDER_PAGE_SIZE`), `page_dots(page_count, current)` +
  `page_dot_alpha`, `PAGE_DOT_ACTIVE_ALPHA`.
- `raku-core::motion::snap_page` (tested): §2.1 snap target
  `round((offset + project(v))/W)`, ±1 page clamp, page-count clamp,
  `PROJECT_R_NORMAL`.
- `raku-core::motion` (this run, tested): `estimate_velocity`
  (least-squares slope, trailing window) + `VelocityTracker`.
- `raku-core::apps` (this run, tested): `spawn_with_activation_token`
  (child env `XDG_ACTIVATION_TOKEN`, `docs/external/gm2-launch.md` §2;
  `spawn` delegates), `wrap_terminal` + `Terminal=true` handling in
  `launch` (terminal emulator via `terminal_command` on `PATH`, `-e`).
- `apps/raku::gtk_app` (this run, feature `gtk`): rendered **page dots**
  (incl. trailing Shelf page; 6pt/9pt, active/inactive alpha),
  **folder 3x3 mini-grid preview** tiles, icon/name resolution shared,
  **paging release velocity** (`VelocityTracker`, 100 ms window →
  `snap_page`, `PROJECT_R_NORMAL`) and correct snap clamp from the page
  at drag start (was clamping from page at drag end). Re-compile-verified
  `--features gtk` + `clippy -D warnings`.
- `apps/raku::launch` re-exports.
- `docs/external/gm2-launch.md` — precise **external** spec.

**External** (not editable here; precise spec `docs/external/gm2-launch.md`
+ `docs/external/glaze-shell-v1.md` + `docs/external/glaze-session-handheld.md`):

- **`glaze_shell_v1.launch_origin(app_id, token, rect, corner)`**,
  **`xdg_activation_v1`**, **splash** (`X-Glaze-SplashColor` / icon plate
  mean), **shared-element open/close** (`mobile/launch_anim.rs`, §5.4,
  `open`/`close` springs, 120 ms first-buffer fade, home/wallpaper
  scaling, finger-driven close, off-page fallback, `R_d`, reduced motion).
- **app PID survives 20 open/close cycles** + `xdg_toplevel.close`
  (compositor).
- **GM2 VM acceptance**: tap icon → `foot` fullscreen with clip animation
  (frame sequence captured); `open-close` p95 ≤ 16.6 ms at T0; PID
  stability; `scripts/vm/shot.sh`; evidence `docs/screens/mobile/bench/`.
  No VM in this repo; **no claim without a run**.
- GM1 externals still apply (`glaze_shell_v1`, Handheld policy, …).

Home seeding uses discovered installed apps (not seeded built-ins, so no
dead icons); `raku-core::apps::AppId` built-ins resolve at launch time.

Not done in-repo yet (later milestones, not GM2-blocking): native
built-in app pages (GM4/GM7; `AppKind::Native` resolves, no page yet),
real compositor gesture velocity handoff (GM3), widgets (GM7), Shelf
page content (GM7; placeholder slot rendered), dynamic colour (GM6),
glass materials (GM6; paper tier only here).

## GM3 — Navigation — done

**In-repo (this run, tested).** `raku-core::nav`, portable, GTK-free;
precise external contract `docs/external/gm3-navigation.md`.

- `nav::homebar::HomeBar` — home-bar recogniser (design §4.1). Consumes
  timestamped samples in pt; bottom-edge band `EDGE_SWIPE_ZONE_PX` = 24
  (consumed); home-indicator pill 134x5@8, `HOME_BAR_BAND_PX` = 34.
  Emits `Began`/`Progress` (1:1 `dx`,`dy`, home-pull `progress`,
  `vx`,`vy`,`speed`, `paused`, `quick_switch`, `rubber_px`)/`Released`.
  Recognition exactly per §4.1: **Home** up `v_y < -800`, or
  `dy > 0.25 H` + `v_y < 300`; **Switcher** up `dy > 0.12 H` + `|v| <
  150` sustained `120 ms` (pause; paused release at `dy > 0.25 H` reads
  Switcher); **Quick switch** `|dx| > 40` + `|dx| > 2|dy|` (`+1` older);
  **Cancel** any other release → spring `CANCEL_SPRING` `(0.32, 1.0)`.
  Velocity = LSQ per axis over trailing `100 ms` (`motion::estimate_velocity`,
  ≥2; external ≥3), incl. idle hold; gesture handoff `v₀` (§5.1).
  From home: up from bar no-op + `FROM_HOME_RUBBER_PX` = 8; Shelf
  reported (`Context::from_shelf`; up again → page 1 shell-side).
- `nav::synth` — deterministic synthetic tracks `home-fast`, `home-drag`,
  `switcher`, `quick-switch-right`, `quick-switch-left`, `cancel`, no
  wall clock/randomness. **GM3 acceptance in-repo: home, switcher,
  quick switch each recognised 20/20.**
- `nav::switcher::Switcher` + `SwitcherCard` + `CloseRequest`: MRU;
  card width `0.72 W`, pitch `0.60 W`, top 150, title row 44 (icon 32),
  radius `R_d`/28, depth `1 − 0.05·|i−focus|` (i≤2), scrub `r = 0.99`;
  swipe-up close `v_y < -600` / `dy > 0.3 H` → `xdg_toplevel.close`,
  **5 s grace, no SIGKILL** (`CARD_CLOSE_GRACE_MS` = 5000); existing
  `nav::card_closes`; `apps` no-kill-on-close. (Compositor-drawn cards;
  sending `xdg_toplevel.close` external.)
- `nav::AppNav::quick_switch` (GM0) + home-bar `Gesture::QuickSwitch`;
  `nav::apply` + `nav::apply_edge_back`.
- `nav::rotation::RotationController` + `Orientation`: 90° snap;
  **400 ms** debounce; `rotation_lock`; phone home portrait; apps
  follow; event = snapshot old frame → configure (**250 ms** ack) →
  spring `motion::ROTATE` `(0.45,1.0)` crossfade `p>0.6`; **PID
  unchanged**. (Sensor + output transform + snapshot external.)
- `nav::edge` edge-back policy (§4.3): **no Wayland back; left-edge**
  inward only; swipes to app; **`X-Glaze-EdgeBack=key`** (`AppEntry.x_glaze
  ["EdgeBack"]`, `X_GLAZE_EDGE_BACK_DESKTOP_KEY`) → compositor sends
  **`KEY_BACK`** via `zwp_virtual_keyboard_v1`; no global back
  intercept. `nav::classify` restricted to left edge.
- `apps/raku` (feature `gtk`, compile-verified; **not linked/run**, no
  GTK4 here): home-bar `GestureDrag` on the consumed bottom band feeds
  `nav::HomeBar`, release applies `nav::apply` to `nav::AppNav`
  (`from_home`/`from_shelf` from shell state). Feature off by default;
  workspace builds/tests without GTK.
- Every piece unit-tested in `raku-core`; `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` green; GTK `--features gtk` clippy clean
  against cached `gtk4` 0.11.5 + `gtk4-layer-shell` 0.8.1 with stub
  pkg-config (`gtk4`, `gtk4-layer-shell-0`, `graphene*`).

**External** (not editable here; precise spec
`docs/external/gm3-navigation.md` + `docs/external/glaze-touch.md` +
`docs/external/glaze-shell-v1.md`):

- `glaze-touch::home_bar` production recogniser + **`glaze_shell_v1.gesture
  (kind, progress, velocity)`** emission (`kind = home|switcher|back|
  shade|qs`); parity with `raku-core::nav::homebar`; synthetic `synth`
  tracks 20/20 on compositor. **GM3 acceptance synthetic 20/20** external.
- **`glaze-compositor mobile/switcher.rs`** drawn cards (1/3-res snapshots,
  2 Hz, 1/3-res, cap 8 LRU); **sends `xdg_toplevel.close`**; 5 s then
  card gone; **no SIGKILL**; app PID stable. `switcher-scrub` p95.
- **Rotation**: `iio-sensor-proxy` + output transform; 400 ms/250 ms;
  snapshot spring `rotate`; **rotation with `foot` keeps PID and
  re-configures within 250 ms**; `rotate` bench scenario. External.
- **Edge-back**: `zwp_virtual_keyboard_v1` `KEY_BACK`; Taoci
  `X-Glaze-EdgeBack=key` override; left-edge pass-through. External.
- **GM3 VM acceptance** (home/switcher/quick-switch 20/20, switcher
  close, rotation PID + 250 ms, edge-back, `switcher-scrub`/`rotate`
  p95 ≤ 16.6 ms, jank ≤ 5 %, `docs/external/bench.md`, `mobile-vm.md`):
  external; **no claim without a run**; not runnable in this repository.
- GM1/GM2 externals still apply (`glaze_shell_v1`, Handheld/tablet,
  `glaze-session`, …).

**Not in GM3**: tablet split/slide-over/floating = **GM8**; native
built-in pages = GM4+; glaze-keys `KEY_BACK` injection wiring = GM5
(`zwp_virtual_keyboard_v1`, external).

## GM4 — System surfaces — done

**In-repo (this run, tested).** Portable `raku-core`, GTK-free; precise
external contract `docs/external/gm4-system-surfaces.md`. Real
backends/server/compositor are external (below). No GTK addition this
milestone (GTK `gtk` feature already off-by-default; no GTK4 here).

- `raku-core::lock` — lock model (§3.1): `LockState`, swipe-up
  `unlock_progress` (blur-in + clock lift), `Lock`/`unlock`, **PIN pad
  4x3 78pt** + `PinKey`, `PIN_COLS=3`/`PIN_ROWS=4`, **wrong PIN
  rejected** (buffer cleared, stays locked, `PinResult::Rejected`),
  `PinVerifier` injected (`FixedPinVerifier` test; **PAM `pam_unix`/
  fprintd external**), **shake 3 cycles 8pt `(0.25,0.3)`** reduced
  motion→red text, date 64pt hero serif **88/88**, ≤3 stacks,
  torch/camera **50pt** long-press **250ms** `Light`, wake **≤100ms**,
  **lock/unlock 20 cycles** (`LOCK_CYCLES=20`, tested). `raku --lock`
  + `ext-session-lock-v1` external.
- `raku-core::notify` — notifications model (§3.2): `Notification`
  (`org.freedesktop.Notifications` fields, `Urgency`, actions, inline
  reply, `replaces_id`, app key), **banner 4s/8s-actions/persistent
  critical**, top 8pt radius22, **max 1 visible**, **coalesce per
  app**, `Notifications::add/dismiss/clear_group/clear_all`, **grouped
  centre** (app stacks 3×8pt, **Clear** per group, **Today/Earlier**,
  `Section`, §11.2 card 358x80), **Focus modes** `DoNotDisturb`/`Sleep`
  /`Work` + per-app allow + schedule (`Focus::allows`, `in_schedule`,
  `FocusMode`); `org.taoci.Glaze.Focus1` external. `notify-send` server
  external. (Glass external GM6; paper fallback.)
- `raku-core::deck` — Quick deck (§3.3): **4-col 72pt gap14** module
  grid, `ModuleKind` (Connectivity 2x2 / Media 2x2 / Brightness + Volume
  1x2 / Rotation-lock / Focus / Torch / Dock / Screen-record /
  Low-power), top-right **40%** trigger, `sheet`, long-press **400ms**,
  active `accent`, **slider 1:1 + `selection` haptic 0/100% + 10%
  detents** (`Slider`, `detent_of`, deduped, never per frame; `Haptic`),
  `Backend` trait (**NM/BlueZ/ModemManager/rfkill, MPRIS, logind, PipeWire,
  Focus1, LED, glaze-dock, ext-image-copy-capture, power-profiles
  external**). **GM4 Wi-Fi→`nmcli radio wifi` external.**
- `raku-core::ember` — Ember + Live tasks (§3.4): `Template`
  (`timer`/`progress`/`media`/`call`/`navigation`/`record`),
  `Start`→id/`Update` **1Hz** (`UPDATE_MIN_INTERVAL_MS`)/`End(linger)`,
  `Fields`, **timer `deadline_ms` shell counts down, 0 app wakeups**,
  `progress 0..1`, `record` **always shown, privacy, not dismissible**,
  **max 2 visible** + lock-screen overflow, `Size` compact **126x36**
  expanded **360x84** full **360x180** radius `h/2`→**40**, spring
  `motion::EMBER` **(0.45,0.76)**, fill **`#141210`**, tap/long-press/
  outside machine, seconds-tick only screen-on+visible. **D-Bus
  `org.taoci.Glaze.LiveTasks1` (`glaze-service`) + `media` MPRIS
  external**; **GM4 `LiveTasks1.Start` counts down 0 wakeups external.**
- `raku-core::haptics` (GM0) reused; **feedbackd + Taoci `taoci.json`
  external** (§5.2).
- `nav::homebar` (GM3) reused for swipe-up unlock; `motion` springs
  reused (`lock::SHAKE_SPRING`, `motion::EMBER`, `motion::SHEET`, `haptics::Light`…). `motion::EMBER` = (0.45,0.76).
- Unit test for every piece; `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` green.

**External** (not editable here; precise spec
`docs/external/gm4-system-surfaces.md`; GM4 acceptance items requiring
them cannot be verified in this repository; **no claim without a run**):

- **`raku --lock`** + **`ext-session-lock-v1`** (served; one lock
  surface/output; **never a fake fullscreen**; wake ≤100ms; last buffer
  kept; DPMS). **PAM `pam_unix` + optional `fprintd`**; **PAM lockout**;
  `glass.thick` PIN pad (GM6; paper). Lock/unlock 20 + wrong-PIN VM
  external.
- **notifications server `glaze-service::notifications`**
  (**`org.freedesktop.Notifications`**); `notify-send`; history;
  **`org.taoci.Glaze.Focus1`** publishing; `replaces_id` semantics;
  `glass`. GM4 `notify-send` external.
- **Quick deck backends**: NetworkManager, BlueZ, ModemManager, rfkill;
  MPRIS; logind `Session.SetBrightness`; PipeWire (`wpctl`→native);
  compositor socket; `Focus1`; LED sysfs; `glaze-dock`; `ext-image-copy-
  capture-v1`; power-profiles-daemon. GM4 `nmcli radio wifi` external.
- **`org.taoci.Glaze.LiveTasks1`** D-Bus (`glaze-service`);
  `media`-auto-MPRIS; §6.8 screen-off kernel timers; **GM4 `gdbus
  call ... LiveTasks1.Start` timer counts down, 0 app wakeups** external.
- **feedbackd** `org.sigxcpu.Feedback.TriggerFeedback`; Taoci `taoci.json`
  (event names **(verify)**); silent-mode; **≤10 ms**. External.
- **`glass.*` materials** = GM6 (paper fallback now). GM1/GM2/GM3
  externals still apply.
- **GM4 VM acceptance** (lock 20 + wrong PIN; `notify-send`; Wi-Fi
  `nmcli`; `LiveTasks1.Start` 0 wakeups; `docs/external/bench.md`,
  `mobile-vm.md`; evidence `docs/screens/`): external.

## GM5 — Keyboard — done

**In-repo (this run, tested).** Portable `raku-core::kbd`, GTK-free;
`glaze-keys-core` reference. External contract
`docs/external/gm5-keyboard.md`. Keyboard app `apps/glaze-keys`,
input-method protocols, `glaze-predict`, `kbd-type` producer external.

- **Geometry** §4.6 + §11.4 normative: reference 390 scales; total keys
  area **244**; predictive **44**; gap **10**; key **36**; row pitch
  **46**; bottom **16**; home band **34**; sheet **278**; landscape
  **172**; key width `(W−2·4−9·6)/10≈32.8`; gap **6**; edge **4**;
  radius **8**; row2 centred; shift/backspace **52.2**; `123` **52.2**;
  emoji **40**; return **80**; `kbd` **(0.38,1.0)**; `glass.thick`.
  (`key_width`, `row2_offset`, consts.)
- **Balloon**: touch-down; **1.4x** width; **56** tall; **4** above;
  **32/36 600**; hide **80 ms** after up; edge shift; **long-press 350
  ms** accent strip (CLDR exemplar slide). `Balloon`.
- **Space-bar cursor mode**: long-press **300 ms**; fade **0.2**;
  **1 char / 12 pt** horiz; **1 line / 24 pt** vert; **arrow keys** via
  `zwp_virtual_keyboard_v1`; `CursorMode`, `ArrowKey` (`KEY_LEFT/RIGHT/
  UP/DOWN`). **GM5 space-bar cursor moves 5 chars in-repo tested.**
- **Prediction**: **3 slots middle=best**; **word after 3 letters**
  (`PREDICT_MIN_PREFIX=3`); `NgramModel` unigram + **bigram** + **user
  n-grams**; `surrounding_text` model; **autocorrect on space/punct**;
  **one backspace reverts** (`Autocorrect::revert`); **disabled
  password/PIN/`sensitive_data`** (`ContentPurpose`, `prediction_allowed`);
  `preedit` model. **GM5 password no predictions in-repo tested.**
- **Layouts** `LayoutKind::{Us,Numeric,Phone,Email,Url,Emoji}` keyed by
  `ContentPurpose`; `us` QWERTY + numeric + phone + email + url;
  **XKB external**. **Emoji 7x4 40pt** model external CLDR/font.
- **Hit model**: `hit_test_adjusted`; **+30 % growth** toward
  high-probability keys (`HIT_GROWTH_MAX`); visual fixed.
- **Key→preedit ≤ 30 ms** `KBD_PREEDIT_BUDGET_MS=30` reuses GM1
  `bench::KBD_KEY_TO_PREEDIT_BUDGET_MS` + `kbd_preedit_within_budget`;
  `motion::KBD`. **kbd-type ≤30 producer external.**
- `haptics` `keyboard-key-pressed`; silent off. Unit tested;
  `cargo fmt/clippy/test` green.

**External** (not editable here; precise spec
`docs/external/gm5-keyboard.md`; GM5 acceptance items requiring them
cannot be verified in this repository; **no claim without a run**):

- **`apps/glaze-keys`** (`glaze`; GTK4 layer-shell OSK; `wayland-client`;
  `zwp_input_method_v2`; **`glaze-keys-core`**; squeekboard fallback
  convergence D7; `glaze-session` supervision; `glass.thick` GM6).
- **`zwp_text_input_v3`, `zwp_input_method_v2` (+popup),
  `zwp_virtual_keyboard_v1`** serving (`glaze-compositor`, GM5; §7.3;
  arrow keys + `KEY_BACK`; `set_preedit_string`; `surrounding_text`;
  `content_purpose`/`content_hint`).
- **`glaze-predict`**: Hunspell + n-gram + `~/.local/share/glaze/keys`
  (local only, clearable); mmapped; CLDR exemplars; emoji
  `fonts-noto-color-emoji`; XKB.
- **kbd-type key→preedit ≤30 ms** producer + `kbd-type` scenario;
  `docs/external/bench.md`, `mobile-vm.md`.
- **GM5 VM acceptance** (GTK4-entry "hello world" synthetic taps;
  prediction after 3; space-cursor 5; password none; `kbd-type`≤30;
  evidence `docs/screens/`): external.
- `glass.*` GM6; `KBD` app-resize spring producer external. GM1–GM4
  externals apply. **feedbackd** `keyboard-key-pressed` external.

## GM6 — Materials — done

**In-repo (this run, tested).** Portable `raku-core::material`; own
Glass tokens `raku-core::theme`; dynamic colour `raku-core::dynamic`
(GM0). **No `glaze-design` dependency** (G3). External contract
`docs/external/gm6-materials.md`. Paper fallback is complete; Glass
additive.

**O1** (allow blur Handheld-only?) **unanswered**; default **paper
tier** until answered (`docs/design.md` §10, `docs/external/adr-00xx-
raku-glass.md`). **GM6 cannot fully close without user O1 + first GPU
runs** (marked external).

- `MaterialTier::{Ultrathin,Thin,Regular,Thick,Paper}` tokens
  `glass.ultrathin|thin|regular|thick|paper`; **paper opaque fallback
  default on T0 / `reduced_effects`** (`effective`); O1.
- `blur_spec` §1.2 table: kawase `n`/`offset`/start `1/2`|`1/4` + tint
  α + saturation + grain; paper none α0.94; **3% grain 256²**; **±1/255
  dither**; `glaze_rim` 1pt; hard warm offset 1.5; **live blur ≤25%,
  ≤2 materials**; T1 frozen; T2 ≤30Hz/2nd-frame; `material_tint`.
- `GpuTier::{T0,T1,T2,T3}`: `from_renderer` (llvmpipe/softpipe/pixman
  → T0); `from_microbench_ms` (`>3`T1/`0.8-3`T2/`<0.8`T3); max Hz
  60/60/90/120; materials/live-blur; cache key; **runtime demote one
  (`>0.9·budget` 2s) / promote (`<0.6·budget` 30s)** `adjust_tier`.
  Microbench + GPU timer + cache **external**.
- `Vibrancy` `material_luma`: 1x1; **≤4Hz**; **0.08 L hysteresis**;
  light/dark label α0.88/0.60/0.35.
- `cached_blur_path`; `CACHED_BLUR_RESOLUTION_DIVISOR=4`;
  `~/.cache/glaze/blur/<hash>.png`; static zero per-frame.
- `Palette::glass` (GM0): `material_tint`, `glaze_rim`, paper/raised,
  WCAG AA `glass_palette_meets_aa`; `dynamic` OKLab + AA; `ColorScheme`.
- Paper tier everywhere in `apps/raku` GTK today; compositor blur
  external.
- Unit tested; `cargo fmt/clippy/test` green.

**External** (not editable here; precise spec
`docs/external/gm6-materials.md` + `docs/external/adr-00xx-raku-glass.md`
+ `docs/external/glaze-shell-v1.md`; **no claim without a run**):

- **`glaze_shell_v1.set_material`**; **`material_luma`**; `ext_background_
  effect_v1` (verify); `glaze-design` **`ThemeFamily::Glass`** + tokens;
  **ADR-00xx-raku-glass** + **O1**. `animate_surface`.
- **`glaze-compositor` `mobile/material/{blur,pool,tier}.rs`** kawase;
  `compile_custom_texture_shader`; `GlesTexture`; texture pool; grain/
  dither; `scripts/gen-textures.py`; **microbench** + `GL_EXT_disjoint_
  timer_query`(verify)/fence; `~/.cache/glaze/gpu-tier.toml`.
- **Damage tracking** §6.2; **direct scanout** §6.3 (GM9; context);
  `wp_presentation`, `wp_content_type_v1`, `linux-dmabuf` v4,
  `wp_linux_drm_syncobj_v1`, `wp_linux_drm_syncobj_v1`, `ext-idle`…
  (`docs/external/wp-presentation.md`, `frame-sched.md`).
- **Dynamic-colour portal**: `org.freedesktop.appearance accent-color`
  + `color-scheme`; Taoci settings portal; `iio-sensor-proxy`;
  sunrise/sunset; crossfade 400; `~/.cache/glaze/dyncolor/`. External.
- **GM6 VM acceptance**: T0 paper auto; H1/H2a T2; Quick deck p95≤6
  H2a; screenshots light/dark/dynamic; `docs/external/bench.md`,
  `mobile-vm.md`. Not verifiable in this repository.
- GM0/GM1 externals apply; GM1 `KBD`/`set_material` ordering on one
  connection.

## GM7 — Widgets, Shelf, search, edit — done

**In-repo (this run, tested).** GM0 `layout`+`shelf`+`edit` reused +
new `raku-core::widget`, `raku-core::search`. External contract
`docs/external/gm7-widgets-shelf-search.md`. Widgets1/server,
glaze-service search, compositor home persistence runtime external.

- `raku-core::widget`: **`org.taoci.Glaze.Widgets1` model** (external
  D-Bus); `KindRegistration`; `Timeline` `(unix_ms,fields)` sorted;
  **`PushTimeline` shell swaps on timestamps, no app wakeups, app
  stopped** (`current`/`next`); **`RequestRefresh` 1/15min/instance,
  foreground unlimited**; deep-link `fields["action"]="app:name"` →
  **`org.freedesktop.Application.ActivateAction`**; sizes/templates
  (`layout::WidgetSize/Template`); **stacks ≤10, 4pt rail**; smart rot
  off. **GM7 timeline acceptance in-repo tested.** Built-in sources
  external. No app code in shell.
- `raku-core::search`: pull-down; **trigger ≥24** not top-edge; **commit
  64 / vy>400**; `kbd`; **merge+rank** `Source::{App,SettingsPage,File,
  Calculator,RecentDocument,Web}`; **no web unless opted in**;
  **`inline_calc` + `eval_expr`** (`calc`; unit conversion external);
  **first results ≤50ms T1/100ms VM**; **56pt rows**. `desktop::search`;
  **`glaze-service::search` external**; `recently-used.xbel`; `localsearch`
  /tracker3/`plocate`; `glaze-settings`. `glass.regular` GM6.
- `raku-core::layout` (GM0+GM2+): **folders** 3x3, **reflow first-fit
  push**, `apply_drop` `DropTarget::{Cell,OnIcon,Folder,Edge}`, folder
  hover 400/1.15, `create_folder`, **versioned `mobile-home.toml`
  `MOBILE_HOME_VERSION=1` save/load** `~/.config/glaze/mobile-home.toml`;
  widget placement. **GM7 acceptance drag-into-folder + persist tested.**
- `raku-core::shelf` (GM0): categories order + `CategoryTile`
  first3+mini + `rest`, frecency `launches·e^(−age/7d)`+time-bucket,
  **Suggestions top4**, **Recently added 14d**, **A–Z `alphabetical`**,
  **desktop-only greyed not hidden**, trailing Shelf. 
- `raku-core::edit` (GM0): jiggle FSM; enter **500**/empty **700**/move
  **>10**; ±1.6° **260** bob0.5 reduced; lifted **1.12**; `reflow`;
  edge **24/600**; folder **400/1.15**; `selection`; exit; `haptics`.
  (`motion::REFLOW`,`PAGE`.) `apply_drop`.
- `motion::REFLOW`/`PAGE`; GM2 `glaze_shell_v1.launch_origin`/
  `xdg_activation`; GM4 `LiveTasks1`. Unit tested; fmt/clippy/test green.

**External** (not editable here; precise spec
`docs/external/gm7-widgets-shelf-search.md`; **no claim without a
run**):

- **`org.taoci.Glaze.Widgets1`** (`glaze-service`); `LiveTasks1` GM4;
  built-in data sources; `glaze-paper`; `xdg_activation_v1` +
  `launch_origin` GM2; app PID. Widget `ActivateAction`.
- **`glaze-service::search`**: settings/files/recent indexes;
  `localsearch`/tracker3 / `plocate`; `recently-used.xbel`;
  `glaze-settings`; unit conversion; optional web. **GM7 search ≤100ms
  VM** + `kbd` + `glass.regular` GM6; `docs/external/bench.md`.
- Compositor-free GTK transforms + `reflow`/`page` emission
  (`glaze-touch`); **feedbackd** haptics; glass GM6.
- **GM7 VM acceptance** (timeline stopped; search≤100; persist after
  restart; `mobile-vm.md`; `docs/screens/`): external.

## GM8 — Tablet — done

**In-repo (this run, tested).** Portable `raku-core::tablet`; `layout`
tablet grids (GM0). External contract `docs/external/gm8-tablet.md`.
`glaze-compositor` `TabletPolicy`/`glaze-wm`, `glaze-dock`, `profile`,
`glaze-session`, `iio-sensor-proxy`, `SW_*`, `ext-foreign-toplevel`
external.

- `TabletPolicy` short side **≥600 pt** (`TABLET_MIN_SHORT_SIDE_PX`;
  `is_tablet`; `layout::DeviceClass::Tablet{Portrait,Landscape}`).
- **Split** `SplitRatio::{Half,Third67,TwoThirds33}` **50/50**,
  **33/67**, **67/33** landscape / **50/50** portrait; `Split::rects`;
  **divider 10pt + 4x36 grip**; **snap spring (0.3,1.0)**
  (`SPLIT_SPRING`); **dragging past 15% closes side**
  (`CLOSE_SIDE_FRAC`, `SplitSnap::CloseLeft/Right`); **GM8
  two-foot-split-67/33-via-divider-drag shape tested**; `glaze-wm`
  `tiled_*` external. **PIDs stable.**
- **Slide-over** `SlideOver` `Left`/`Right`; **375pt**; **12pt inset**;
  own mini home bar; **off-edge stash + 4pt tab**; stash/restore tested.
- **Floating** `FloatingStage`; **≤4**; corner resize **32pt**;
  **min 320x320**; `glass.regular` GM6; `glaze-wm` stacking.
- **Entry** `entry_zone`; dock drag; **left/right 25% split**, **centre
  float**, **edge slide-over**; `···`. 
- `profile(name)` `handheld|tablet|desktop|docked`; `profile=desktop`
  → **pad page**; **§7.2 docked/undocked home unchanged, PID-stable**
  external; **keyboard+trackpad → Desktop profile** external.
- `layout` tablet 6x5/8x4 + dock; `motion::ROTATE`; `nav::rotation`.
  Unit tested; fmt/clippy/test green.

**External** (not editable here; precise spec
`docs/external/gm8-tablet.md`; **no claim without a run**):

- **`glaze-compositor policy/tablet.rs` `TabletPolicy`**; `glaze-wm`
  tiling `tiled_*` + stacking; `WindowPolicy`; Handheld off-path.
- **`glaze-dock`** (D2) + `profile=desktop`; **`glaze-touch`** tablet +
  `SW_TABLET_MODE`/`SW_DOCK`/`SW_LID`; **`ext-foreign-toplevel-list_v1`**;
  `glaze-session`; **`iio-sensor-proxy`** + output transform (GM3);
  `glass.regular` GM6; pad page; keyboard/trackpad Desktop.
- **GM8 VM acceptance** (1280x800; 67/33 divider; slide-over; PIDs;
  `docs/external/bench.md`, `mobile-vm.md`): external. GM1–GM7
  externals apply. **GM9** 50 dock/undock PID-stable noted.

## GM9 — Device hardening — done

**In-repo (this run, tested).** Builds on GM1 `raku-core::sched`
(`DeadlineScheduler`,`IdleTracker`) + `raku-core::bench`/`raku-bench`
(`docs/external/bench.md`) + new `raku-core::power` + `material`.
External contract `docs/external/gm9-device-hardening.md`. **Hardware
(H1/H2a/Pi5/VM), Smithay 0.7, DRM, wp_*/ext_*, battery, 50-cycle, no
baseline without a run; external.** GM9 can't close without real runs.

- `raku-core::sched` (GM1 reused): render-deadline `start = next_vblank
  −(EMA p95 CPU+GPU +1ms)`, `render_start_ns`, `is_missed`,
  `IdleTracker` no-render-idle, reset, §6.7 §6.8; `raku-bench` §6.10
  GM1. 
- `raku-core::power` §6.8 `RenderPolicy::{Idle,ClockOnly,Animating,
  Video,ScreenOff}`; idle no render/PSR; clock 1min **60x20**;
  `should_render`, `frame_callbacks` (screen-off 0; occluded ≤1Hz;
  `xdg suspended`); video `cadence_hz` `VIDEO_CADENCES_HZ`
  `video_refresh_hz` **VRR mult** else **nearest ≥**; **`wp_content_
  type_v1` `ContentType::{Video,Game}`**; `Thermal`; **low-power/`warm`
  cap 60** + `LOW_POWER_DEMOTE_MATERIAL_ONE_TIER` + `LOW_POWER_EMBER_
  SECONDS_OFF`; **wakeups compositor≤2/s raku≤1/min glaze-service≤2/s
  500ms**; scanout `SCANOUT_TARGET_FRAC=0.95` + `scanout_fraction` +
  `ALLOW_*_SCANOUT` + auto-hide 3s; `HOME_INDICATOR`. `material::adjust_
  tier`, `GpuTier::max_hz`. 
- `material` §6.1 GPU tier + runtime demotion (GM6); §6.2 damage; §6.3;
  §6.4; §6.5; §6.7 §6.8 arithmetic tested. `nav` PID-stable (no respawn
  GM3/GM8); `ember` §6.8; `apps` no-kill. Unit tested; green.

**External** (not editable here; precise spec
`docs/external/gm9-device-hardening.md` + `frame-sched.md` +
`wp-presentation.md` + `bench.md` + `mobile-vm.md`; **no claim without a
run**; hardware):

- **Direct scanout** `DrmCompositor`, `FrameFlags::ALLOW_PRIMARY_PLANE_
  SCANOUT|ALLOW_OVERLAY_PLANE_SCANOUT` **(verify Smithay 0.7)**;
  overlay; `linux-dmabuf` v4 scanout; **`wp_linux_drm_syncobj_v1`
  (verify)**; `wp_content_type_v1`; auto-hide; **`scanout_frames/
  frames`**; H2a/Pi5; not VM. **GM9 scanout≥95%** external.
- **90/120 Hz**, **VRR `VRR_ENABLED`**, video cadence, PSR,
  **`ext-idle-notify-v1`**, **`zwp_idle_inhibit_manager_v1`**, `wp_
  presentation`, `wp_content_type_v1`, **`wp_linux_drm_syncobj_v1`**,
  `GL_EXT_disjoint_timer_query`(verify), `frame_sched.rs`, `wp_
  presentation.rs`, damage/atlas; `power-profiles-daemon`, `iio-
  sensor-proxy`, UPower. 
- **Bench** `glaze-compositor --bench`, `frames.jsonl`, `raku-bench`
  gate/baseline, `ci-gate.sh`, `run-vm.sh`, `mobile-vm`, `idle-60s`
  + GM9 scenarios; baseline saved on device. 
- **GM9 acceptance**: **H2a scanout≥95% video; idle wakeups §6.8;
  1 h screen-on idle battery measured + recorded; 50 dock/undock
  cycles PID-stable Raku**; hardware H1/H2a; **not verifiable in this
  repository.** GM1/GM6/GM8 externals apply.

**ALL in-repo milestones GM0–GM9 done; remaining work is external.**

Core-apps note (honest scope): milestone coverage is complete; per-app
**native pages** beyond home + system surfaces are not individually
claimed. `raku-core::apps` built-ins (`AppId::ALL`, `AppKind::Native`)
resolve at launch; **Clock + Calculator** have portable logic
(`clock`,`calc`, tested) and native models are in `raku-core`
(lock/notify/deck/ember/kbd…); Phone/Messages/Browser/Files/Camera/
Photos/Weather/Notes either launch external Taoci apps or their backends
are external (`docs/external/`, no claim without a run). GTK app shell
(`apps/raku`, `gtk`, compile-verified only, no GTK4 here) renders home.

ALL MILESTONES DONE

## Look pass (2026-12-09) — in progress

Visual language reset to Xavi's rules (`docs/design.md` §1, §1.6, §1.7, §5.1):
Google structure and icons, CN-phone glass chrome and springs, minimal.

- Icons: 24 flat templates in `assets/icons/mobile/` (`scripts/gen-icons.py`),
  no tile, no gradient, no gloss, small radii and square caps. Colours are role
  tokens filled from the wallpaper, matugen style (`raku-core::icons`:
  primary, secondary, tertiary at hue +60°, on). The Taoci icon is the brush
  mark from taoci-site's favicon. `Plate` is gone from `raku-core::apps`.
- Springs: open, close, sheet, page and press retuned and folder, unlock and
  recents added, from the glass design pack (`raku-core::motion`).
- Chrome tokens: `raku-core::theme::chrome` (glass fill over tint, edge
  highlight, one accent, radii).
- Shell: wallpaper background, themed icons, glass dock, search and folders,
  status bar with time, Ember slot and status glyphs, status ink from
  `label_on_wallpaper_top`, press scale 0.92, icon shadow.
- Wallpapers: four flat SVGs in `assets/wallpapers/` (`scripts/gen-wallpapers.py`).

Not verified: the GTK shell is compile-checked only (stub pkg-config, no
GTK4 here, ari offline), never run. Known weak spot: on busy multicolour
wallpapers a themed icon can sit on a band of its own hue (waves: red icons on
the red band); the shadow helps but does not fix it. Dynamic colour still seeds
grey wallpapers with terracotta and applies Taoci warmth; that predates this pass.
Google Sans Flex licence to verify before shipping it.
