# External spec: `glaze-session` Handheld shell selection

Source: `docs/design.md` §0 G1, §7.1, §7.2, §8 GM1; convergence D1/D8.
**External — `glaze-session` (+ Taoci config); not implemented in this
repository.** Raku stands alone as a `glaze-compositor` client; it does
not read or modify glaze-session itself.

## `[shell] handheld`

Taoci config (`~/.config/taoci/config.toml`, schema owned by glaze-session;
fallback path (verify)):

```toml
[shell]
handheld = "raku"     # "raku" | "tilesde"; default per open decision O2
# desktop shell unchanged: existing `[shell]` desktop key; not set here
```

- **O2 default** (`docs/design.md` §10): TilesDE on new installs until
  answered; Raku selectable. When `handheld = "raku"`, start `raku`
  (`apps/raku`, GTK4 + gtk4-layer-shell, `docs/design.md` G4); when
  `tilesde`, start TilesDE. Both are ordinary `glaze-compositor` clients
  in Handheld profile; no logout; apps are not restarted (convergence D4).
- **Supervision**: glaze-session supervises `raku` **and** `glaze-keys`
  (G5; `apps/glaze-keys`, `zwp_input_method_v2` + `zwp_virtual_keyboard_v1`;
  squeekboard fallback); restart-on-crash; hand shell selection; set
  `[shell] handheld`. (`docs/design.md` §7.1 `glaze-session`.)
- **Profile**: glaze-compositor emits `{"event":"profile","name":...}` /
  `glaze_shell_v1.profile(name)`; `profile=desktop` event shape
  (`docs/design.md` §7.2): `{"event":"profile","name":"desktop"}` — Raku
  hides home/Ember, shows pad page; undock restores; `raku` hides
  home/Ember when docked (not required for GM1; `docs/external/convergence-p0-p3.md` P4).
- Materials only in Handheld; `org.freedesktop.appearance`
  `accent-color`/`color-scheme` published by Taoci portal backend
  (`docs/design.md` §1.1, convergence §6) — GM6, not GM1.

## GM1 minimum

For GM1 acceptance Raku needs only: glaze-compositor Handheld policy
(`docs/external/convergence-p0-p3.md` P3) + profile event; glaze-session
already starts `raku` when `handheld = "raku"` OR the compositor can be
started with `raku` manually. **No Raku behaviour in GM1 depends on
glaze-session `[shell]` parsing**, but P3 testing uses it.

**Acceptance (external):** `handheld = "raku"` boots Raku; `=tilesde`
boots TilesDE; keyboard supervised; switching reconfigures not restarts
apps; PIDs stable.
