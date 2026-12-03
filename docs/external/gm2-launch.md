# External spec: GM2 launch (`glaze_shell_v1.launch_origin`, xdg-activation, splash, shared-element open/close)

Source: `docs/design.md` GM2, §1.3, §4.1, §5.4, §7.3; GM2 acceptance.
**External — `glaze-protocols` + `glaze-compositor` + `glaze-session`; not
implemented in this repository.** Raku (`apps/raku`, feature `gtk`) is a
client; `raku-core` stays GTK-free and glaze-free.

In-repo GM2 provides: `apps/raku` GTK4 + gtk4-layer-shell home grid, dock,
pages, folders, paper tier (feature `gtk`, off by default where GTK4 /
gtk4-layer-shell are absent); `raku-core::layout` geometry incl. launch
rect + `0.225·w` corner; `raku-core::desktop` registry; portable
`raku-core::apps::{launch, resolve_launch, spawn}`. This document is what
must exist **outside** this repo for the compositor-visible parts of GM2.

## 1. `glaze_shell_v1.launch_origin`

See `docs/external/glaze-shell-v1.md`. GM2 requirements, precisely:

- Request: `launch_origin(app_id: string, token: string, rect: (x,y,w,h) int32/fixed,
  corner: fixed)`.
- `app_id`: freedesktop app id of the app being launched (matches the id
  the shell put on the home item; Raku built-ins use `dev.taoci.Raku.*`
  or shell-internal handling and **don't** call this).
- `token`: `xdg_activation_v1` activation token the shell obtained
  (`xdg_activation_v1.get_activation_token`, `set_app_id`, `set_serial`,
  `commit`) **and** passes to the launched app (`XDG_ACTIVATION_TOKEN`
  env and/or `xdg-activation` startup notification) so the new toplevel
  is matched (§5.4 "toplevel matched by xdg-activation-v1 token").
- `rect`: **icon rect** in compositor-global pt at the moment of tap
  (`raku-core::layout::icon_rect` + current page scroll offset +
  `launch_origin` placement); for apps on non-visible pages the shell
  scrolls first; missing rect → compositor falls back to `0.5 W` rect at
  page centre fading to 0 (§5.4 "Icon not on the current page").
- `corner`: `0.225 * rect.w` (`LAUNCH_CORNER_RATIO`, §1.3); morph
  superellipse n=4.6 → rounded rect over p ∈ [0, 0.5].
- Sent **once per launch**, before/while spawning; ordered on the same
  Wayland connection as surface commits; **never wait for the app**
  (§5.4: animation starts on touch-up; slow app shows splash at full
  size until first buffer).

## 2. `xdg_activation_v1` (Wayland, §7.3 "to add"; GM2)

- Compositor advertises `xdg_activation_v1`.
- Shell creates token, passes to spawned process; compositor matches
  `xdg_toplevel` by token; token expiry/reuse per upstream spec.
- Launch shell MUST NOT require app cooperation for animation start
  (splash fallback covers non-cooperating apps).

## 3. Shared-element open/close (compositor `mobile/launch_anim.rs`, §5.4)

**Spring** `open` (0.40, 0.86) on progress `p ∈ [0, ~1.005]`, seeded `v₀`,
retarget keeps `(x, v)` (§5.1); reduced motion → 150 ms crossfade;
`close` (0.38, 0.88); reversed on tap-during-open. Exact formulas in
`docs/design.md` §5.4 (clip rect, corner, content scale/placement, icon α,
splash, first-buffer α 120 ms smoothstep, home layer scale/α, wallpaper
scale, close four-spring `c_x, c_y, w, r` + aspect blend `q`, finger-driven
`g`, off-page target, `R_d` target, `R_d` = `panel_corner_radius_pt` from
device TOML, VM 0 → switcher cards 28). Raku portable spring math is
`raku-core::motion::SpringParams` (`open`/`close` tokens tested); the
compositor runs it inside its loop (§6.6 `animate_surface`).

## 4. Splash (§5.4)

- Before first client buffer, fill clip rect `C` with splash colour:
  `X-Glaze-SplashColor` from the app's desktop entry
  (`raku-core::desktop::DesktopEntry::splash_color`, `x_glaze`), else
  **icon plate mean colour** (icon average; `raku-core::dynamic` sampling
  can compute it shell-side, but compositor may also sample).
- Splash at full size while waiting for first buffer; first buffer α
  smoothstep over 120 ms independent of `p`.
- Icon glyph drawn centred in `C`, constant `i_w`, α `1 − smoothstep(0,
  0.35, p)` until first buffer replaces it.

## 5. App identity & process lifetime (GM2 acceptance)

- `app_id` matching: `xdg_toplevel.app_id` == launch `app_id` (+ token);
  `StartupWMClass` fallback. **No app rewriting**.
- **App PID survives 20 open/close cycles**: compositor/shell must not
  kill or respawn on close; `xdg_toplevel.close` on close request;
  Raku `apps::spawn` never kills children; `app PID survives 20
  open/close cycles` measured externally (VM screenshot/script check,
  `scripts/vm/shot.sh`, `docs/screens/mobile/bench/`; **not claimable in
  this repo**).
- Home layer hiding during open/close (§5.4) is compositor-side; shell
  stops its own animations when occluded (`xdg suspended`, §6.8).

## 6. Launchable discovery linkage

- `apps/raku` uses `raku-core::desktop::scan` on
  `XDG_DATA_HOME/applications` + `XDG_DATA_DIRS/*/applications`
  (freedesktop precedence, `Hidden` masking, `NoDisplay`, `OnlyShowIn` /
  `NotShowIn`, `TryExec`, `DBusActivatable`); `glaze-service` registry
  (§7.2 shared registry/search/launch) **should** be the authoritative
  source when present; Raku keeps its own scan as fallback. Not
  implemented in this repo beyond scan + portable launch.

## GM2 acceptance mapping (external parts; cannot be verified here)

- `glaze_shell_v1.launch_origin` + `xdg_activation_v1` + splash +
  shared-element open/close → **external** (this doc + `glaze-shell-v1.md`).
- `glaze-session` `[shell] handheld = "raku"`, supervise `raku` +
  `glaze-keys` → `docs/external/glaze-session-handheld.md`.
- `glaze_shell_v1` `set_material`/`animate_surface` → GM6.
- VM acceptance (tap icon → `foot` fullscreen with clip animation frame
  sequence; `open-close` p95 ≤ 16.6 ms T0; app PID survives 20
  open/close; `open-close` bench scenario `bench/scenarios/open-close.toml`
  + `docs/external/bench.md`; evidence `docs/screens/mobile/bench/`) →
  **external**; no VM here; no claim without a run.
