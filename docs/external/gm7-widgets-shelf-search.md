# External spec: GM7 Widgets, Shelf, search, edit

Source: `docs/design.md` §2.1–2.5, §7.1, §7.3, §11.1–11.2, §5.1
(`reflow`/`page`), §5.2; GM7 row. **External — `glaze-service`
(`Widgets1` + search sources), `glaze-compositor`, `glaze-touch`,
`xdg_activation_v1`, `localsearch`/tracker3 / `plocate`, `glaze-settings`,
`glaze-paper`, `recently-used.xbel`; not implemented in this
repository.** Raku stands alone. Portable models in `raku-core`
(`layout`, `widget`, `shelf`, `edit`, `search`, `calc`, `motion`,
`haptics`), tested; GM1 `LiveTasks1`/`xdg_activation` notes apply.

GM7 in-repo (this repository, tested): `raku-core::widget` timelines;
`raku-core::search` pull + merge + inline calc; `layout` folders/reflow/
versioned `mobile-home.toml` persistence (**GM7 drag-into-folder +
persist tested**); `shelf`; `edit`; GM0. Everything below external.

## 1. `org.taoci.Glaze.Widgets1` (`glaze-service`, GM7; §2.2)

- **No app code in shell.** Declarative templates + data. **External
  D-Bus session `org.taoci.Glaze.Widgets1`.**
- `RegisterKind(app_id s, kind s, sizes as, template s)`;
  `PushTimeline(instance s, entries a(xa{sv}))` `(unix_ms, fields)`;
  `RequestRefresh(instance s)` → `RefreshWanted(instance)`.
- **Shell swaps entries at timestamps itself; no app wakeups.** App
  stopped. `raku-core::widget::Timeline`. **GM7 acceptance**: timeline
  swaps entries on time with app stopped (in-repo model; server
  external).
- `RequestRefresh` rate **1/15 min per instance**; foreground app
  unlimited.
- Deep link `fields["action"] = "app_id:action-name"` →
  **`org.freedesktop.Application.ActivateAction`**.
- Sizes small 2x2 / medium 4x2 / large 4x4 / extra-large 8x4 tablet;
  templates `glance`/`gauge`/`photo`/`list`/`media`/`calendar`
  (`layout`); home placement + `reflow`. `glass.thin`; radius 22/24.
  **Stacks** ≤10 one size; vertical swipe; **4pt dot rail**; smart
  rotation off. **Built-in sources** clock/world, battery (UPower +
  BT), calendar (EDS/ICS), weather (opt-in off O4), media (MPRIS),
  photos (local) external. `LiveTasks1` GM4 external.
- Glass `glass.thin` GM6 external.

## 2. Shelf (§2.3) — in-repo GM0/GM7 + external

- Last page; trailing Shelf slot. Categories `Categories` main +
  additional order: **Suggestions** (frecency launches·e^(−age/7d) +
  time-of-day bucket, top4), **Recently added** (14d), Internet,
  Productivity, Creativity, Media, Games, Development, Education,
  Utilities, Other (`raku-core::shelf`). `Category::TILE_PREVIEW`=3 +
  mini-grid rest; `glass.thin` 2x2 tile §11.2. **A–Z scrubber**;
  `shelf::alphabetical`. **Desktop-only apps greyed, not hidden**
  (`desktop_only`; convergence §3; `desktop::desktop_only`).
- Frecency (`shelf`); first-seen `recently_added`. Shelf rendering GTK
  external; compositor wallpaper-blur backdrop `glass.thin` GM6.

## 3. Pull-down Search (§2.4) — in-repo model + external sources

- Trigger 1-finger pull ≥**24** anywhere home **not top-edge strip**;
  rubber in; **commit 64 or vy>400**; `kbd`; home `glass.regular`.
  `raku-core::search::Pull`. `motion::rubber_band`. GM3 home-bar band.
- **Sources merged + ranked** `glaze-service::search` **external**:
  apps (`desktop::search`, `shelf`), **Settings pages static
  `glaze-settings`**, **files** `localsearch`/tracker3 else `plocate`,
  **inline calculator + unit conversion** (`search::inline_calc`;
  `calc`; unit external), **recent documents `recently-used.xbel`**.
  **No web unless opted in.** `search::merge`.
- **First results ≤50 ms T1 / 100 ms VM**; fixed **56pt rows**; no
  layout jumps. **GM7 acceptance search first results ≤100 ms in VM
  external.** Field §11.2 `glass.thick` etc.
- `glaze-service::search` settings/files indexing external.

## 4. Edit (jiggle) mode (§2.5) — in-repo `raku-core::edit`

Portable FSM + `layout`. Enter long-press **500** icon → context menu
(Edit home/Share/Remove/app actions); move **>10** while held or
long-press **700** empty → edit `medium`; jiggle ±1.6° period **260**
random phase alt +0.5 bob; reduced motion no jiggle + 2pt outline + "–";
drag lifted **1.12** level-3; neighbours `reflow (0.32,0.82)`; page
edge **24** hover **600** flip `selection`; folder hover **400** →
1.15 merge; drop creates/adds folder (named shared category);
widgets "+" gallery `layout` first-fit push; exit Done/home/tap-empty;
**persist `~/.config/glaze/mobile-home.toml` versioned**
(`layout::save/load`, `MOBILE_HOME_VERSION=1`).
**GM7 acceptance**: drag icon across pages + into folder, **layout
persists after restart** (in-repo tested); reflow `reflow`. Compositor-
free GTK transform external; haptic feedbackd external.

## 5. `xdg_activation_v1` / `glaze_shell_v1` (GM2/GM7; external)

- Widget `ActivateAction`, Shelf launch, search launch use
  **`xdg_activation_v1`** + `glaze_shell_v1.launch_origin`
  (`docs/external/gm2-launch.md`, `glaze-shell-v1.md`); app PID stable.
- `glaze-paper::Loupe`, `GlassSheet`, `MaterialRegion` GM6 external.

## GM7 VM acceptance (external; no claim without a run)

`Widgets1` timeline swaps with app stopped; search first results ≤100
ms VM; drag icon across pages + folder persist after restart; `kbd`;
`docs/external/bench.md`, `mobile-vm.md`. Not verifiable in this
repository.
