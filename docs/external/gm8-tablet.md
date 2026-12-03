# External spec: GM8 Tablet

Source: `docs/design.md` §4.4, §4.5, §4.6, §7.1 `TabletPolicy`, §7.2,
§7.3, §1.3 (tablet grids), §5.1 `rotate`, §11.5; convergence §1/§4, D2;
GM8 row. **External — `glaze-compositor` `policy/tablet.rs` + `glaze-wm`
+ `profile`, `glaze-touch`, `glaze-dock`, `iio-sensor-proxy`, `glaze-
session`, `ext-foreign-toplevel-list-v1`; not implemented in this
repository.** Portable `raku-core::tablet` + `raku-core::layout`
tablet grids (GM0) tested; **all PIDs stable**; no claim without a run.

GM8 in-repo (this repository, tested): `raku-core::tablet`
(`TabletPolicy`, `SplitRatio`, `Split`, `SplitSnap`, `SlideOver`,
`FloatingStage`, `entry_zone`, geometry), `layout::DeviceClass::Tablet*`
+ `tablet_span` + `grid()`. Everything below external.

## 1. `TabletPolicy` (`glaze-compositor policy/tablet.rs`, `glaze-wm`)

- Short side **≥600 pt** tablet (`TABLET_MIN_SHORT_SIDE_PX`;
  `layout::DeviceClass`); `TabletPolicy` vs `HandheldPolicy`; same
  compositor; `WindowPolicy` trait; **phone home portrait; tablets
  rotate** (`nav::rotation`; `iio-sensor-proxy` external); `motion::
  ROTATE`.
- **Split** 2 apps; ratios **50/50**, **33/67**, **67/33** (landscape)
  or **50/50** (portrait); `raku-core::tablet::SplitRatio`. **Divider
  10 pt + 4x36 grip**; drag **snap spring (0.3,1.0)**; **dragging past
  15 % closes that side** (`SplitRatio::snap`, `CLOSE_SIDE_FRAC=0.15`,
  `SplitSnap::{CloseLeft,CloseRight}`). `glaze-wm` tiling `tiled_*`.
  **GM8 acceptance**: 1280x800 landscape two `foot` **split 67/33 via
  divider drag**; **all PIDs stable**; `rotate`.
- **Slide-over**: **375 pt** column floating left/right; **12 pt
  inset**; **own mini home bar**; swipe off-edge **stash; 4 pt tab
  remains** (`SlideOver`, `SLIDE_OVER_*`). **stash/restore** GM8.
- **Floating**: **≤4** resizable windows on `glass.regular` stage
  (GM6); corner resize **32 pt**; **min 320x320**; `glaze-wm`
  stacking; `FloatingStage`.
- **Entry**: drag icon from dock up into app area; **left/right 25 %
  zones split**, **centre floats**, **edge column slides over**;
  **`···` handle** top of each app; **dock drag entry**;
  `entry_zone`, `ENTRY_SIDE_FRAC=0.25`. `glaze-dock` (`docs/external/
  glaze-touch`, convergence D2) external.
- **Keyboard + trackpad attached**: pointer; user may switch screen to
  **Desktop profile** (convergence single-output); `profile(name)`
  `handheld|tablet|desktop|docked`; **dock event `profile=desktop`** →
  Raku hides home/Ember, shows **pad page** internal output; Glaze
  desktop shell maps external output Clay; **undock** focused app
  becomes handheld app, home unchanged (§7.2); **50 dock/undock cycles
  PID-stable** GM9. Raku touches no desktop path (`WindowPolicy`,
  `[shell] handheld`, `glaze-session`, external).

## 2. `glaze-wm`, `glaze-dock`, `glaze-touch`, `ext-foreign-toplevel-list_v1`

- Tiling + stacking + `tiled_*`; `glaze-dock` D2 + `profile=desktop`
  override (convergence §1); `glaze-touch` tablet gestures +
  **`SW_TABLET_MODE`/`SW_DOCK`/`SW_LID`** events (`docs/external/
  glaze-touch.md`, `convergence-p0-p3.md`); `ext-foreign-toplevel-list-
  v1` window list. **PIDs never respawned on split/slide/float/rotate.**

## 3. Raku tablet rendering (GM8 in-repo + external shell)

- `raku-core::layout` tablet grids 6x5 portrait / 8x4 landscape etc
  (§1.3); tablet dock 10 pinned + divider + 3 recents + multitask
  source (§2.1, §11.5); tablet search etc. Raku portable; **GTK
  tablet shell external** (GTK can't run here; `apps/raku` feature
  `gtk`). **Pad page** §7.2 external compositor `profile`.

## GM8 VM acceptance (external; no claim without a run)

VM tablet head **1280x800 landscape**: two `foot` split **67/33** via
divider drag; **slide-over stash/restore**; floating; **all PIDs
stable**; `docs/external/bench.md`, `mobile-vm.md`. Not verifiable in
this repository.
