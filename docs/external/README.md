# External work specifications

Raku is a shell in this repository (`crates/raku-core` + `crates/raku-bench` + `apps/raku`,
standalone; "no dependency on GlazeDE", `docs/design.md` §0 G3). Some work
named by `docs/design.md` **must happen outside this repository**. Per the
run rules we do not edit other repositories; instead we write precise specs
here and mark them **external** in `docs/PROGRESS.md`. Nothing in this
directory is claimed implemented or tested here.

Targets (from `docs/design.md` §7 and `convergence.md` in `glaze`):

- `glaze-compositor` (Smithay) — protocols, frame scheduler, policy, bench
- `glaze-protocols` — `glaze-shell-v1.xml`
- `glaze-touch` — new portable crate in `glaze`
- `glaze-session` — `[shell] handheld`, supervision
- `glaze-design` — Glass theme family (ADR + paper fallback)
- `glaze-service` — notifications, `LiveTasks1`, `Widgets1`, `Focus1`
- TilesDE — consume `glaze-touch`, run as Handheld client (convergence D8/P3)
- Taoci / GlazeDE — settings portal, `[shell]` selection

Shared references inside `docs/design.md`: §6.5 icon atlas, §6.6 animation,
§6.7 frame pacing, §6.8 battery, §6.9 memory, §6.10 bench, §7.2/§7.3
protocols, GM1–GM9 roadmap.

## Specs

| Doc | External item | Needed for |
|---|---|---|
| `convergence-p0-p3.md` | convergence **P0** dual-head VM + hotplug, **P1** output roles, **P2** touch, **P3** Handheld policy | GM1 |
| `glaze-touch.md` | `glaze-touch` crate: recogniser, home bar, velocity, resampler, `synth` | GM1 P2, GM3 |
| `glaze-session-handheld.md` | `[shell] handheld`, supervision, profile event | GM1 P3, GM2 |
| `wp-presentation.md` | `wp_presentation` serving + vblank feedback | GM1, §6.7, GM9 |
| `frame-sched.md` | `frame_sched.rs` deadline scheduling, idle→no render, wakeups | GM1, §6.7/§6.8, GM9 |
| `bench.md` | `bench.rs` trace mode, JSONL schema, scenarios, `run-vm.sh`/`ci-gate.sh`, baseline, VM gate | GM1, §6.10, GM9 |
| `mobile-vm.md` | aarch64 QEMU mobile VM rig, heads, touch, QMP hotplug, M4 rig | GM1, `docs/external/bench.md` |
| `glaze-shell-v1.md` | `glaze-shell-v1.xml` private protocol | GM0 ADR, GM2+, GM6 |
| `gm2-launch.md` | GM2 launch: `launch_origin`, `xdg_activation_v1`, splash, shared-element open/close, app PID stability, VM acceptance | GM2 |
| `gm5-keyboard.md` | GM5 keyboard: `apps/glaze-keys` + `glaze-keys-core`, `zwp_text_input_v3`/`zwp_input_method_v2`/`zwp_virtual_keyboard_v1`, `glaze-predict`, geometry, hit, prediction, cursor, kbd-type ≤30 ms | GM5 |
| `gm4-system-surfaces.md` | GM4 system surfaces: `ext-session-lock-v1` + `raku --lock`, PAM/fprintd, PIN pad + shake, wake ≤100 ms; notifications `org.freedesktop.Notifications` + centre + Focus1; Quick deck modules + backends; `org.taoci.Glaze.LiveTasks1` Ember; VM acceptance | GM4 |
| `gm3-navigation.md` | GM3 navigation: home-bar recogniser parity, `glaze_shell_v1.gesture`, compositor switcher + `xdg_toplevel.close` 5 s grace/no SIGKILL, rotation (400 ms/250 ms/`rotate`, PID-stable), edge-back policy (`X-Glaze-EdgeBack=key`, `KEY_BACK`, no global back), VM acceptance | GM3 |
| `gm9-device-hardening.md` | GM9: scanout, 90/120, VRR, cadence, PSR, idle, syncobj, wakeups, bench, soak, dock PID | GM9 |
| `gm8-tablet.md` | GM8: `TabletPolicy`, split/slide-over/floating, dock drag, profile=desktop pad page, PID-stable, tablet grids | GM8 |
| `gm7-widgets-shelf-search.md` | GM7: `org.taoci.Glaze.Widgets1`, timelines/refresh/deep-link, Shelf, pull-down search merge + ≤100ms, edit/jiggle + persistence | GM7 |
| `gm6-materials.md` | GM6 materials: `set_material`, kawase pipeline, Glass tiers, paper fallback, O1, GPU T0-T3 + microbench + demotion, vibrancy, cached blur, damage, scanout, dynamic-colour portal | GM6 |
| `adr-00xx-raku-glass.md` | ADR-00xx-raku-glass + Glass family + paper fallback (O1) | GM0, GM6 |

Canonical bench scenario TOMLs shipped **in this repository** at
`bench/scenarios/`; `docs/external/bench.md` references them. The in-repo
summariser/gate is `raku-bench` (`scripts/bench/`); external `summarize.py`
is unnecessary, but `scripts/bench/run-vm.sh` + `ci-gate.sh` in
`glaze-compositor` should call `raku-bench`.
