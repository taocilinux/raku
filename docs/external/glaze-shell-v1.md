# External spec: `glaze-shell-v1.xml` (`glaze-protocols`, `glaze-compositor`)

Source: `docs/design.md` §1.2, §6.6, §7.3, GM0; convergence. **External —
new crate `glaze-protocols` + `glaze-compositor` implementation + ADR;
not implemented in this repository.** Raku (GM2+) is a client; `raku-core`
stays GTK-free and `glaze`-free.

## Requirement

Private Wayland protocol `glaze_shell_v1`, generated server/client
(`wayland-scanner`), **one Wayland connection ordered with commits** for
anything per-frame; control socket only tooling/tests (§7.3). Protocol XML
in `glaze-protocols`, `docs/adr` ADR-00xx-**glaze-shell-v1** (GM0
acceptance; not in this repo — `docs/external/adr-00xx-raku-glass.md`
notes it).

### Requests

- `launch_origin(app_id, token, rect, corner)` — rect = icon rect
  `(x,y,w,h)`, corner = `0.225·w` (§1.3; §6.2 shared-element
  `r_i=0.225·i_w`); `token` = `xdg_activation_v1` token; drives
  shared-element open/close + splash; `xdg_activation_v1` "to add" §7.3;
  `xdg-activation` token links icon animation to new toplevel (GM2).
- `set_material(surface, region, tier, radius)` — Glass tier
  `ultrathin|thin|regular|thick|paper`; `paper` opaque fallback default;
  compositor draws blurred backdrop + tint + saturation + grain behind
  declared region; GTK transparent there; Handheld-only; O1 (`docs/
  design.md` §1.2, `docs/external/adr-00xx-raku-glass.md`); GM6. GM1
  needs nothing here.
- `animate_surface(surface, prop, target, response, damping)` — spring
  params + target, compositor-run; `(response s, damping ratio ζ)`;
  GTK only redraws content (§6.6); GM2+. 
- … (`glaze_shell_v1` other entries TBD; protocol versioned.)

### Events

- `gesture(kind, progress, velocity)` — `kind` = `home|switcher|back|
  shade|qs`… (`glaze-touch`, P2, §6.6); `progress`,`velocity`; Raku
  `raku-core::nav::Gesture` consumes; GM3. `glaze-touch` control-socket
  JSON mirrors (`docs/external/glaze-touch.md`).
- `material_luma(surface, luma)` — 1x1 last mip mean colour; ≤4 Hz; 0.08
  L hysteresis; shell picks light/dark label set (§1.2 vibrancy); GM6.
- `profile(name)` — `handheld|tablet|desktop|docked...`;
  `{"event":"profile","name":...}` control-socket equivalent
  (`docs/design.md` §7.2 `profile=desktop`; `docs/external/
  glaze-session-handheld.md`); GM1 emits at least `handheld`.

## Wayland protocols matrix reference (§7.3, status to add unless noted)

`zwlr_layer_shell_v1` served; `ext_session_lock_v1` served; `zwp_text_
input_v3`/`zwp_input_method_v2`(+popup)/`zwp_virtual_keyboard_v1` to add
(GM5); `xdg_activation_v1` to add (GM2); `wp_presentation`
`docs/external/wp-presentation.md` GM1; `wp_content_type_v1` to add GM9;
`linux-dmabuf` v4 + `wp_linux_drm_syncobj_v1` check/add GM9;
`wp_fractional_scale_v1`/`wp_viewporter` served; `ext_idle_notify_v1`/
`zwp_idle_inhibit_manager_v1` to add GM9; `ext_image_copy_capture_v1`
to add; `ext_foreign_toplevel_list_v1` served; `ext_background_effect_v1`
later (verify upstream); xdg-desktop-portal Taoci backend.

**GM1 requires only `wp_presentation`, touch, Handheld (P0–P3), frame
scheduling, bench**; `glaze_shell_v1` is external and needed by GM2/GM6.
**Not verifiable in this repository.**
