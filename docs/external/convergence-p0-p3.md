# External spec: convergence P0–P3 (glaze-compositor)

Source: `docs/design.md` §0 G1/G4, §7.2, §8 GM1; `convergence.md` §1–§8 in
`glaze/docs/design/`. **External — not implemented in this repository.**
Compositor changes are in `glaze-compositor` (+ `glaze-touch`, TilesDE for
P3); this document is the precise contract Raku relies on.

Common rules (convergence): apps are **re-configured, never restarted**
(D4); no logout/session switch (D1); policy trait `WindowPolicy`, Handheld
vs Desktop behind it; desktop code paths untouched; PID stability is an
acceptance criterion everywhere.

---

## P0 — dual-head VM + hotplug (rig; repo: `vm/` + `glaze-compositor`)

Build aarch64 QEMU dual-head VM (convergence D9/D10; `docs/external/mobile-vm.md`):

- QEMU `virtio-gpu-pci,max_outputs=2`, `virtio-multitouch-pci`
  (check `qemu-system-aarch64 -device help | grep multitouch`; fallback
  `virtio-tablet-pci` + existing `touch`/`swipe` JSON commands from
  `glaze-touch::synth`, convergence §7 note).
- Guest sees two DRM connectors (`modetest -c` /
  `/sys/class/drm/card0-Virtual-*/status` lists two).
- QMP `device_add`/`device_del` `usb-kbd`/`usb-mouse` dock-input hotplug.
- sysfs connector `status` writes (`echo off/on` on `Virtual-2`).
- QMP `screendump ... head` per output.
- Restrictive QMP socket; VM state only under `$HOME/fedeos/vm`.
- **Separately**, the GM1 bench rig uses one head 828x1792@2 mobile VM
  (`docs/external/bench.md`, `docs/external/mobile-vm.md`).

**Acceptance (P0):** two connectors; after `echo off` then `echo on` on
`Virtual-2`, `udevadm monitor -k` shows a `drm` change event (or the
fallback is chosen and recorded in convergence.md). Verify
`virtio-multitouch-pci` in P0.

**Glaze-compositor part:** `backend/udev.rs` `UdevEvent::Changed` +
`scan_connectors()` rescan must **emit a fact** (not only relayout
left-to-right); hotplug debounce handled downstream (P4 `glaze-dock`,
out of GM1 scope but facts must already flow). EDID parse
manufacturer/product/serial with fallback connector-name + mode-list hash.

---

## P1 — output roles

- Output role enum incl. `Primary`, `Secondary`; window manager runs on
  role-`Primary`.
- Control socket: `{"kind":"set-output-role","output":"Virtual-2","role":"primary"}`;
  query current roles; roles switchable at runtime on a running session.
- Moving the Primary role reconfigures windows on the affected outputs
  (size, states, `configure_bounds`, scale — D4); **PIDs unchanged**;
  layer-shell surfaces re-placed per output.

**Acceptance (P1):** `set-output-role ... role=primary` moves a running
`foot` to head 1; screendump head 1 shows it, head 0 shows only layers;
existing desktop VM checks unchanged.

---

## P2 — touch + `glaze-touch`

See `docs/external/glaze-touch.md`. Compositor changes:

- **touch seat**: libinput touch events → `wl_touch` to the correct client
  on the correct output; touch→output mapping per `/usr/share/kiln/devices/
  <compatible>.toml` (also `/usr/share/taoci/devices/`, name TBD — (verify));
  post-rotation logical coordinates; `wl_touch.frame` grouping; raw
  `wl_touch` events to clients **unmodified**; touches starting in a
  consumed edge band are swallowed (`glaze-touch::Verdict::Consume`),
  everything else passes through.
- **gesture emission**: compositor-side recogniser (`glaze-touch`) emits
  JSON `{"event":"gesture","name":"home"|"switcher"|"back"|"shade"|"qs",
  "edge":..., "progress":..., "velocity":...}` on the control socket and
  `glaze_shell_v1.gesture` (`docs/external/glaze-shell-v1.md`); gestures
  recognised in the same loop iteration as the touch event (§6.6);
  transforms update same iteration.
- **resampling** for compositor gestures only: resample to
  `target_presentation_time - 5 ms`; interpolate between two latest samples
  or extrapolate linearly ≤ 8 ms; never further (§6.7); libinput timestamps
  preserved; clients get raw events.
- touch-down→first-presented-frame in compositor gesture ≤ 2 refresh
  periods + scanout (≤ 33 ms @60 Hz, ≤ 20 ms @120 Hz), measured
  libinput→presentation (§6.7).

**Acceptance (P2):** `virtio-multitouch-pci` touch on head 0 reaches a
GTK4 test app (`WAYLAND_DEBUG` shows `wl_touch.down`); bottom-edge fast
swipe emits `{"event":"gesture","name":"home"}`; the moved recogniser
tests (6+; convergence says 6 moved tests; TilesDE has `gesture.rs` +
tests) pass on macOS in `glaze-touch`; **this is also GM1's acceptance
"touch reaches a GTK4 app (WAYLAND_DEBUG)"**.

---

## P3 — Handheld policy

- `policy/handheld.rs` `HandheldPolicy` implementing `WindowPolicy`
  (convergence D1); `policy/tablet.rs` `TabletPolicy` (GM8, out of GM1
  scope); Desktop keeps current `wm.rs`.
- **Handheld mode**: internal output rotated to portrait (output
  transform; `wp_fractional_scale_v1`/`wp_viewporter` already served);
  apps `xdg_toplevel` fullscreen on the app output; shell occupies
  layer-shell surfaces only; **home gesture returns to shell**
  (`glaze-touch` home + `glaze_shell_v1.gesture`); app PIDs stable;
  `xdg_toplevel.close` used to close (not kill) apps.
- **Profile selection**: `[shell] handheld = "raku" | "tilesde"`
  (`docs/design.md` G1) in Taoci config; `glaze-session` starts one shell
  (`docs/external/glaze-session-handheld.md`); profile `handheld` vs
  `desktop` switching is **P4** (convergence) / GM1 lists only P0–P3 +
  the `profile(name)` event in `glaze_shell_v1`; for GM1 emit
  `{"event":"profile","name":"handheld"}` at startup.
- convergence D7 OSK: `zwp_text_input_v3`, `zwp_input_method_v2` (+popup
  surface), `zwp_virtual_keyboard_v1` (Smithay 0.7); **GM5 for Raku**,
  listed here because P3 must not break it; squeekboard fallback.
- convergence D8: TilesDE `compositor/` stops being a separate compositor;
  its gesture recogniser + JSON protocol move to `glaze-touch`; TilesDE
  runs as a normal `glaze-compositor` client in Handheld.

**Acceptance (P3, convergence form):** boot Handheld: screendump head 0
shows the shell at portrait px (Raku GM2 replaces TilesDE here for Raku
builds); launching an app from the shell makes it fullscreen; home
gesture returns to shell; app PID alive. **GM1 subset:** Handheld policy +
profile event; Raku shell itself is GM2.

---

## Out of GM1 scope (do not require for GM1 acceptance)

P4 docked switch + `glaze-dock`, P5 pad+OSK, P6 form-factor hints/compat
scaling/shared appearance, P7 soak, materials (GM6), `glaze_shell_v1`
set_material etc. (GM0/GM2+). `wp_linux_drm_syncobj_v1`,
`wp_content_type_v1`, `ext_idle_notify_v1`, `zwp_idle_inhibit_manager_v1`
(GM9; `docs/external/frame-sched.md` notes them).

**Verification commands** (on the external repos + VM; not runnable here):
the P0–P3 acceptance lines above; `cargo test --workspace` in `glaze`
(`glaze-touch` tests on macOS); `scripts/vm/shot.sh NAME mobile`.
