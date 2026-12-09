# Raku: phone and tablet shell (design and optimisation plan)

Status: design, not implemented. Written 2026-11-19. Scope: **Raku**, a second handheld shell for Taoci next to TilesDE. TilesDE (Qt6/QML, tiles, `fedeos/tilesde`) is out of scope here and is not changed by this plan.

Inputs read: `GLAZE.md`, `docs/decisions.md`, `docs/visual-spec.md`, `docs/overhaul-plan.md`, `docs/compositor.md`, `docs/architecture.md`, `docs/design/convergence.md`, `crates/` (esp. `glaze-design::{theme,motion}`, `glaze-compositor::{anim,render,backend/udev,state}`, `glaze-shell-core::{form_factor,mobile}`), `tilesde/docs/mobile-motion.md`. **(verify)** marks external facts not yet confirmed; check before depending on them.

Visual reference (iOS-style home screen: widgets, icon grid, dock, search pill): `docs/design/reference/ios-home.png` (look only; original assets).

Units: **pt** = logical px (output scale applied by the compositor). Springs are `(response s, damping ratio ζ)`. "VM" = the Taoci aarch64 QEMU VM (HVF, virtio-gpu without virgl, llvmpipe).

---

## Build order (decision)

1. **Daily-use first.** Reachability, big touch targets, fast launch, reliable back/home/switcher, readable type, working core apps (Phone, Messages, Browser, Notes, Clock, Files, Settings), real data and empty states, battery and performance. Judged by whether it is good to live with on a phone.
2. **Then iOS-style polish.** Glass materials, widgets, motion, icon style and layout refinement, moving closer to the mockups in `docs/mockups/`. No step 2 change may hurt step 1.
3. Raku must stand alone: own tokens and crate dependencies, no dependency on GlazeDE.

## 0. Position and decisions

| # | Decision |
|---|---|
| G1 | Raku is an **alternative handheld shell**, a client of `glaze-compositor` in the **Handheld** profile from `convergence.md` (D1). `[shell] handheld = "raku" \| "tilesde"` in the Taoci config; `glaze-session` starts one. Both share compositor policy, `glaze-touch`, `glaze-dock`, OSK protocols, notifications server, session lock. |
| G2 | Feel: modern, fluid, glassy, rounded, spring-driven. Look: Google's design language (Material 3, Pixel) for structure, type and app icons, with the glass chrome and spring feel of Chinese phones (HyperOS, ColorOS, OriginOS). Minimal: if an element does not help someone use the phone, it goes. No Apple or Google assets, logos, wallpapers or non-free fonts. |
| G3 | New theme family **Glaze Glass** (`ThemeFamily::Glass` in `glaze-design`). Desktop keeps Clay/Classic. `decisions.md` says "no blur" for the desktop style; Glass is **mobile-only** and needs **ADR-00xx-raku-glass** plus user approval (open decision O1). Every Glass surface has an opaque **paper** fallback that is the default on software rendering. |
| G4 | Shell UI: GTK4 + gtk4-layer-shell (`decisions.md` Q2), app `apps/raku`. Everything gesture-driven or frame-critical (app open/close, switcher, home-bar, sheet reveal transforms, materials/blur, rotation) runs **inside the compositor**, so GTK frame drops never drop a gesture frame. |
| G5 | Own keyboard **`glaze-keys`** (input-method-v2 + virtual-keyboard-v1 + layer-shell) because the design needs a predictive row, emoji, space-bar cursor and key balloons. squeekboard (convergence D7) stays the fallback and the TilesDE keyboard. |
| G6 | Names: island = **Ember**, live surfaces = **Live tasks**, app library = **Shelf**, pull-down search = **Search**, control centre = **Quick deck**. |

---

## 1. Visual language

### 1.1 Dynamic colour from the wallpaper

Implemented as `glaze-design::dynamic` (pure Rust, unit tested on macOS).

| Step | Spec |
|---|---|
| Sample | Box-downsample wallpaper to 112x112, linear sRGB to OKLab. |
| Cluster | Weighted k-means, k = 8, k-means++ with fixed seed (deterministic), 10 iterations. |
| Seed | Clusters with share ≥ 5 % and chroma C ≥ 0.04; score = share^0.5 · C; best wins. None chromatic: brand terracotta `#D97757`. |
| Taoci warmth (default on) | hue' = hue + clamp(0.15 · Δ(hue_brand − hue), ±15°). Keeps every palette subtly warm: the identity hook. |
| Tonal ramp | OKLCH, L ∈ {0.98, 0.95, 0.90, 0.80, 0.70, 0.60, 0.50, 0.40, 0.30, 0.20, 0.12}, C = min(C_seed, gamut_max(L, h)). |
| Roles | `accent` L 0.62 light / 0.76 dark; `accent_text` chosen for ≥ 4.5:1; `material_tint` L 0.96 C 0.012 (light) / L 0.18 C 0.015 (dark); `label_on_wallpaper` from the mean L of the top 15 % (status bar, lock clock) and bottom 8 % (home indicator). |
| Gates | Re-uses `color::contrast_ratio`; test `dynamic_roles_meet_aa` over the 6 shipped wallpapers + 200 random images. |
| Cost / cache | ≤ 30 ms per wallpaper change on a Cortex-A72 **(verify)**; cached by wallpaper SHA-256 in `~/.cache/glaze/dyncolor/`. |
| Publish | `org.freedesktop.appearance` `accent-color` and `color-scheme` through the Taoci settings portal backend (convergence §6), so GTK/libadwaita apps follow. |

Static fallback palette (used when dynamic colour is off; values from the glass design pack, `raku-core::theme::chrome`):

| Role | Light | Dark |
|---|---|---|
| App background / card | `#F2F4F8` / `#FFFFFF` | `#10141A` / `#1A2028` |
| Text on wallpaper | `#FFFFFF`, secondary 72 % | same |
| `accent` | `#0A62D6` | `#5AA9FF` |
| Glass fill over tint | `rgba(255,255,255,0.15)` over `rgba(4,14,44,0.26)` | same |
| Glass edge | 1 pt top highlight 38 % white, 1 pt hairline 9 % white | same |

One accent only, for switches, sliders and selection. Red (destructive) and green (success) stay separate. The glass tint follows the wallpaper: the shipped blue wallpaper gets a dark blue tint, a warm wallpaper needs a warm one. The tint is what keeps white text readable on a bright wallpaper, never remove it.

Scheme: `light | dark | auto`. Auto = `iio-sensor-proxy` `LightLevel` with hysteresis (dark below 15 lux for 60 s, light above 60 lux) when a sensor exists, else a sunrise/sunset table from the time zone (no network, no geoclue by default). Wallpapers carry light/dark variants (existing manifest); the switch crossfades 400 ms.

### 1.2 Materials, vibrancy and GPU cost

Materials are drawn by the compositor behind a region a shell surface declares (`glaze_shell_v1.set_material`, §7.3). GTK surfaces stay transparent there.

| Tier token | Blur (dual-kawase) | Tint α | Saturation | Grain | Use |
|---|---|---|---|---|---|
| `glass.ultrathin` | 2 iterations, offset 2.0, start 1/2 | 0.18 | 1.35 | 2 % | Ember, banners over video |
| `glass.thin` | 3 it, offset 2.5, start 1/2 | 0.30 | 1.45 | 3 % | dock, folders, widgets |
| `glass.regular` | 3 it, offset 3.5, start 1/4 | 0.45 | 1.50 | 3 % | Quick deck, notification centre, switcher scrim |
| `glass.thick` | 4 it, offset 3.5, start 1/4 | 0.62 | 1.40 | 3 % | keyboard, sheets, lock PIN pad |
| `paper` (fallback) | none | 0.94 opaque | 1.0 | grain set (`texture.rs`) | every surface on GPU tier T0 or `reduced_effects` |

- Final composite: blurred backdrop · saturation matrix, mix with tint, add grain (pre-tiled 256² texture from `scripts/gen-textures.py`) and a ±1/255 dither (kills banding on 8-bit panels). Grain on glass is the "glaze over paper" signature.
- **Vibrancy** without per-pixel blending: the 1x1 last mip of the kawase chain is the region's mean colour; the shell gets `material_luma` events and picks the light or dark label set (primary α 0.88, secondary α 0.60, tertiary α 0.35). Updated at most 4 Hz, with 0.08 L hysteresis.

Estimated cost per material at 1080x2340, full-screen region, texel fetches (down pass 5 taps, up pass 8 taps, composite 1 bilinear):

| Tier | Fetches / frame | Adreno 630 **(est.)** | Mali-G52 / V3D 4.2 **(est.)** | llvmpipe |
|---|---|---|---|---|
| ultrathin (dock-size strip 1080x300) | 1.3 M | 0.1 ms | 0.6 ms | 6 ms |
| regular (full screen) | 10.5 M | 0.6 ms | 4–6 ms | 45–50 ms (TilesDE shade measured 50 ms) |
| thick (keyboard 1080x900) | 5 M | 0.3 ms | 2–3 ms | 25 ms |

Budget rule: **live blur ≤ 25 % of the GPU frame budget**, at most 2 live materials per frame. Static backdrops (home, lock: wallpaper only) use a **cached blurred wallpaper** (rendered once per wallpaper/size/tier, 1/4 res, `~/.cache/glaze/blur/<hash>.png`), sampled with the parallax UV offset: zero per-frame blur. Folders and dock over home blur only the wallpaper and dim the icons under them (deliberate approximation).

### 1.3 Icon mask and grid

- No mask and no tile. An app icon is the shape itself (§1.6); the cell only sets its keyline box.
- Touch feedback is a press scale to 0.92 on the `press` spring, never a highlight plate.

| Device class (short side) | Cols x rows | Icon | Label | Side margin | Dock |
|---|---|---|---|---|---|
| Phone compact 360–399 pt | 4 x 6 | 60 pt | Caption 12/16, 1 line, ellipsis | 24 pt | 4 slots |
| Phone large 400–440 pt | 4 x 6 (x7 if height ≥ 900) | 64 pt | 12/16 | 26 pt | 4 |
| Tablet portrait 744–834 pt | 6 x 5 | 72 pt | 13/18 | 48 pt | up to 10 + 3 recents |
| Tablet landscape | 8 x 4 | 72 pt | 13/18 | 72 pt | same |

Cell width = (W − 2·margin)/cols; row pitch = (grid height)/rows, min icon + 32 pt. Phones keep home in portrait; tablets rotate.

### 1.4 Typography

Google Sans Flex (OFL **(verify licence before shipping)**) for everything, Inter as the fallback, then Noto Sans. One family: numerals use the same face with tabular figures (`tnum`) wherever numbers change. No serif display face.

| Style | Size/line (pt) | Weight | Tracking | Use |
|---|---|---|---|---|
| Hero | 88/88 | 400 | −0.02 | lock clock (stacked two lines, light weight) |
| Display | 56/60 | 600 | −0.022 | Ember expanded timer, widget hero |
| Large title | 34/40 | 700 | −0.022 | app/page headers |
| Title 1 / 2 / 3 | 28/34, 22/28, 20/26 | 700 / 650 / 600 | −0.021 / −0.018 / −0.017 | sheets, sections |
| Headline | 17/22 | 600 | −0.013 | list titles, notification app name |
| Body | 17/24 | 400 | −0.013 | default text |
| Callout / Subhead | 16/22, 15/20 | 400 | −0.011 / −0.009 | secondary content |
| Footnote | 13/18 | 400 | −0.003 | notification body |
| Caption / Micro | 12/16, 11/14 | 500 | +0.000 / +0.005 | icon labels, badges |

Text scale setting 0.85–1.6 multiplies sizes; icon labels cap at 1.3x and switch to 3 columns above 1.3x.

### 1.5 Depth, radii, spacing

| Level | Shadow (pre-baked 9-slice, never runtime Gaussian) | Example |
|---|---|---|
| 0 | none | wallpaper, pages |
| 1 | hard 1.5 pt warm offset 10 % + 0/2/6 pt soft 6 % | icons, widgets |
| 2 | 0/8/24 pt 12 % light, 28 % dark | dock, banners, folders open |
| 3 | 0/16/40 pt 16 % light, 36 % dark | sheets, lifted icon in edit mode |

Radii: display corner `R_d` from the device TOML (`panel_corner_radius_pt`, VM 0, switcher cards then use 28). Sheets 28 top; widgets 22 (phone) / 24 (tablet); Quick deck modules 22; buttons pill. Nested rule: r_inner = r_outer − padding. Spacing 4 pt grid. Hit targets ≥ `MIN_TOUCH_TARGET_PX` (48) even when the visual is 44.

### 1.6 Icon rules and first icon set

The rule: an icon is a flat shape you can recognise in one glance, in solid colours only, with no tile behind it, no gradient and no gloss. If it needs a gradient or a highlight to read, the shape is wrong.

1. Style follows Google's product icons: simple geometric shapes, rounded joins, 2 to 4 solid colours from one shared palette so the set matches: blue `#1A73E8`, red `#EA4335`, yellow `#FBBC04`, green `#34A853`, grey `#5F6368`, light `#E8EAED`, white. No outlines-only glyphs, no black tiles (the dark Terminal tile in early mockups is the example of what not to do).
2. 48-unit grid, shapes inside a 40-unit live area, SVG only. Checked at 16 px and in one colour before it ships.
3. Labels sit under the icon in white with a soft shadow for legibility on the wallpaper.
4. Third-party icons are never redrawn and never put on a plate; they show as shipped.
5. Provenance in `assets/LICENSE.md`.

First set (24, `assets/icons/mobile/`): Files, Settings, Terminal, Camera, Photos, Clock, Calendar, Notes, Music, Calculator, Weather, Messages, Contacts, Software, Text Editor, Documents, System Monitor, Recorder, Maps, Mail, Browser, Phone, Video, Taoci (arches). Folders are glass (chrome), not icons.

### 1.7 Status bar and app chrome

From the clock mockup (`docs/mockups/png/13-clock.png`), layout only:

- Status bar 47 pt: time left (Headline, tabular), Ember centred under the camera cutout (black pill, shows a running Live task such as a timer), signal, Wi-Fi and battery right as solid glyphs.
- Large title 34/40 bold at the top of an app page, a single trailing action (`+`) in the accent colour, collapsing to a 17 pt bar on scroll.
- Lists: name over a secondary line, value right-aligned, hairline separators inset to the text.
- Bottom tab bar: 4 destinations max, solid glyph over a 12 pt label, active tab in the accent colour, others secondary. A hairline divides it from content.
- Home bar 134x5 pt, centred 8 pt above the bottom edge.

---

## 2. Home screen

### 2.1 Grid, pages, folders, dock

- Pages scroll horizontally (GTK, kinetic). Snap target = round((offset + project(v))/W) clamped to ±1 page from the start page (projection §5.3, deceleration 0.998/ms). Edge pages rubber-band (§5.3).
- Page dots: 6 pt dots, 9 pt pitch, active α 1.0, others 0.35; long-press on the dot strip → scrub (one page per 24 pt of travel, `selection` haptic per page).
- Wallpaper parallax: 0.12 x page offset, max 40 pt total travel.
- Folders: 3x3 mini-grid preview on a `glass.thin` tile; open = shared element from the tile to a 300x300 pt (phone) panel, 9 per page, paged; name edits inline; title Title 2.
- Dock: 4 slots phone, height 92 pt, `glass.thin`, radius 32, inset 12 pt from sides and 8 pt above the home indicator. Tablet: up to 10 pinned + divider + 3 recents, also used as the multitask drag source (§4.5).

### 2.2 Widgets

| Size | Phone cells | Tablet cells | Templates |
|---|---|---|---|
| small | 2x2 | 2x2 | `glance`, `gauge`, `photo` |
| medium | 4x2 | 4x2 | `glance`, `list`, `media` |
| large | 4x4 | 4x4 | `list`, `calendar`, `photo` |
| extra-large | — | 8x4 | `list`, `media` |

- **No app code in the shell.** Widgets are declarative templates filled with data. D-Bus `org.taoci.Glaze.Widgets1` on the session bus (served by `glaze-service`): - `RegisterKind(app_id s, kind s, sizes as, template s)` - `PushTimeline(instance s, entries a(xa{sv}))` with entries `(unix_ms, fields)`; the shell swaps entries at their timestamps itself, no app wakeups. - `RequestRefresh(instance s)` → signal `RefreshWanted(instance)` to the app, rate-limited to 1 per 15 min per instance (foreground app: unlimited). - Deep link: `fields["action"] = "app_id:action-name"` → `org.freedesktop.Application.ActivateAction`.
- Built-in data sources (no app needed): clock/world clock, battery (UPower, includes Bluetooth devices), calendar (EDS if installed, else ICS files), weather (opt-in, off by default), media (MPRIS), photos (local folder).
- Stacks: up to 10 widgets of one size, vertical swipe, 4 pt dot rail; smart rotation off by default.

### 2.3 Shelf (auto-categorised app library)

Last page. Categories from desktop-entry `Categories` (main + additional), in order: **Suggestions** (on-device frecency: launches · e^(−age/7 d) + time-of-day bucket match, top 4), **Recently added** (registry first-seen time, 14 days), Internet (`Network`, `WebBrowser`, `Email`, `Chat`), Productivity (`Office`), Creativity (`Graphics`, `AudioVideo` editors), Media (`AudioVideo`, `Audio`, `Video`, `Player`), Games (`Game`), Development, Education, Utilities (`Utility`, `System`, `Settings`), Other. Category tile: `glass.thin` 2x2 of the first 3 icons + a mini-grid of the rest. Tap the search field → alphabetical list with an A–Z scrubber. Desktop-only apps (convergence §3 hints) are greyed, not hidden.

### 2.4 Search (pull-down)

- Trigger: 1-finger pull down ≥ 24 pt anywhere on a home page (not the top edge strip). Field rubber-bands in with finger, commits at 64 pt or v > 400 pt/s; keyboard rises with spring `kbd` (§5.1), home blurs to `glass.regular` (cached wallpaper + live blur only on T2+).
- Sources, merged and ranked by `glaze-service::search`: apps, Settings pages (static index from `glaze-settings`), files (`localsearch`/tracker3 when installed, else `plocate`), inline calculator and unit conversion, recent documents (`recently-used.xbel`). No web results unless opted in.
- Latency: first results ≤ 50 ms after a keystroke on T1 hardware, 100 ms in the VM; results update without layout jumps (fixed 56 pt row height).

### 2.5 Edit (jiggle) mode

| Step | Spec |
|---|---|
| Enter | long-press 500 ms on an icon → context menu (Edit home, Share, Remove, app actions); moving > 10 pt while held, or long-press 700 ms on empty space → edit mode, `medium` haptic. |
| Jiggle | rotation ±1.6°, period 260 ms, random phase per icon, alternating direction, plus 0.5 pt vertical bob. Reduced motion: no jiggle, a static 2 pt outline and "–" badges. |
| Drag | lifted icon scale 1.12, level-3 shadow, follows finger with zero lag (compositor-free, GTK transform). Neighbours reflow with spring `reflow` (0.32, 0.82). |
| Page edge | hover within 24 pt of a side for 600 ms → page flip. |
| Folder | hover on an icon 400 ms → target scales 1.15 and a glass folder forms under it; drop creates a folder named after the shared category. |
| Widgets | "+" opens a gallery sheet; drop snaps to the widget's cell span; reflow solver in `raku-core::layout` (first-fit with push, tested). |
| Exit | Done button, home gesture, or tap empty space. Layout written to `~/.config/glaze/mobile-home.toml` (versioned schema). |

---

## 3. Lock screen, notifications, Quick deck, Ember

### 3.1 Lock screen

- Client: `raku --lock` over `ext-session-lock-v1` (already served, `handlers/session_lock.rs`), one lock surface per output. PAM (`pam_unix`, optional `fprintd`), never a fake fullscreen window.
- Layout: date Headline at 64 pt from top, hero clock (88/88 light, stacked) below it, coloured `label_on_wallpaper`; up to 3 notification stacks at the bottom; torch and camera quick buttons 50 pt pills at bottom corners (long-press 250 ms + `light` haptic).
- Unlock: swipe up from the bottom (home-bar gesture); progress drives the wallpaper blur-in and clock lift; PIN pad on `glass.thick`, 4x3 keys 78 pt circles. Wrong PIN: horizontal shake 3 cycles, 8 pt, spring (0.25, 0.3) (reduced motion: red text only).
- Wake latency: power button → first lit frame ≤ 100 ms: the lock surface's last buffer is kept, DPMS on, no re-render needed.

### 3.2 Notifications

- Server: existing `glaze-service::notifications` (freedesktop `org.freedesktop.Notifications`). Shell shows banners and the centre.
- Banner: top, 8 pt inset, `glass.ultrathin`→`thin`, radius 22, 4 s (8 s with actions, persistent for `urgency=critical`); swipe up dismisses, pull down expands actions and inline reply. Max 1 banner visible, queue coalesces per app.
- Centre: swipe down from the top-left 60 % of the status bar. Grouped by app (stack shows 3 offset cards, 8 pt step), "Clear" per group; time sections Today / Earlier.
- Focus modes (`Do not disturb`, `Sleep`, `Work`): per-app allow lists, schedule, published as `org.taoci.Glaze.Focus1` so apps can query.

### 3.3 Quick deck (control centre)

Swipe down from the top-right 40 % (phone) or top-right corner (tablet). `glass.regular`, 4-column module grid, module 72 pt, gap 14 pt.

| Module | Size | Backend |
|---|---|---|
| Connectivity (Wi-Fi, Bluetooth, mobile data, airplane) | 2x2 | NetworkManager D-Bus, BlueZ, ModemManager, rfkill |
| Media | 2x2 | MPRIS |
| Brightness / Volume sliders | 1x2 each (vertical) | logind `Session.SetBrightness`, PipeWire (`wpctl` → native later) |
| Rotation lock, Focus, Torch, Dock mode, Screen record, Low power | 1x1 | compositor control socket, Focus1, LED class sysfs, `glaze-dock` override (convergence §1), `ext-image-copy-capture-v1`, power-profiles-daemon |

Sliders follow the finger 1:1, haptic `selection` at 0/100 % and each 10 % detent for volume. Long-press a module (400 ms) → expanded sheet. Edited in Settings → Quick deck.

### 3.4 Ember (island) and Live tasks

- Ember is a pill centred under the status bar (or around the camera cutout when the device TOML has `cutout_rect`): compact 126x36 pt, expanded 360x84 pt, full 360x180 pt, radius = h/2 then 40. Spring `ember` (0.45, 0.76). Black-ink fill (`#141210`) in both schemes so it merges with cutouts; T0 same.
- API, D-Bus `org.taoci.Glaze.LiveTasks1` (served by `glaze-service`, rendered by the shell): - `Start(app_id s, template s, fields a{sv}) → id s` ; templates: `timer` (monotonic `deadline_ms`, the shell counts down itself), `progress` (0..1 + label), `media` (auto from MPRIS, no app call needed), `call`, `navigation` (maneuver glyph + distance), `record` (mic/camera/screen in use: always shown, privacy indicator, not dismissible). - `Update(id, fields)` limited to 1 Hz per task; `End(id, linger_s)`. - Max 2 tasks visible (compact split left/right); others on the lock screen list.
- Tap → expand; long-press → full with actions; tap outside → compact. Seconds digits update only while the screen is on and Ember visible (§6.8).

---

## 4. Navigation

### 4.1 Home bar gestures (bottom edge)

Indicator pill 134x5 pt, 8 pt from bottom, colour from sampled luma of the content under it (1x1 downsample every 250 ms). Gesture band 24 pt (`EDGE_SWIPE_ZONE_PX`). Recogniser in `glaze-touch::home_bar` (compositor).

| Gesture | Recognition | Result |
|---|---|---|
| Home | up, release with v_y < −800 pt/s, or dy > 0.25 H and v_y < 300 pt/s | app card flies to its icon (§5.4) |
| Switcher | up, dy > 0.12 H, then |v| < 150 pt/s for 120 ms (pause) | cards appear under the finger |
| Quick switch | horizontal along the bar, |dx| > 40 pt and |dx| > 2|dy| | previous/next app in MRU, cards slide 1:1 with the finger |
| Cancel | any other release | spring back (0.32, 1.0) |
| From home | up from the bar on home | no-op (rubber 8 pt); up again from Shelf → page 1 |

While the finger is down, every value tracks the finger continuously; only the release is spring-animated (same rule as `overhaul-plan.md` §3.3).

### 4.2 App switcher

- Cards = window texture snapshots at 1/3 output resolution (refreshed on switcher entry and when a background app commits, max 2 Hz), radius `R_d` or 28. Horizontal deck: card width 0.72 W, overlap pitch 0.60 W, depth scale 1 − 0.05·|i−focus| for i ≤ 2. App icon 32 pt + Headline title above each card.
- Swipe card up (v_y < −600 pt/s or dy > 0.3 H) → close (`xdg_toplevel.close`, then the process gets 5 s before the card disappears, no SIGKILL from the shell).
- Drawn entirely by the compositor (`mobile/switcher.rs`); the title text is CPU-painted once per title like `frame.rs` titles.

### 4.3 Back and top edges

- Wayland has no "back" request. Left-edge swipes go **to the app** (libadwaita `AdwNavigationView` and GTK do their own swipe-back). Apps flagged `X-Glaze-EdgeBack=key` in a Taoci override get a compositor swipe that sends `KEY_BACK` via the virtual keyboard path. No global back intercept.
- Top edge: left 60 % → notifications, right 40 % → Quick deck (phone); tablet uses status-bar halves the same way.

### 4.4 Rotation

`iio-sensor-proxy` (`net.hadess.SensorProxy`) → compositor output transform. Debounce 400 ms of stable orientation. Sequence: snapshot old frame, configure apps with new size (ack timeout 250 ms, like the convergence freeze), animate the snapshot rotating 90° with spring (0.45, 1.0) while crossfading to the first new frame at p > 0.6. Phone home stays portrait; apps follow unless `rotation_lock`. Touch input transformed with the output.

### 4.5 Tablet multitasking (`policy/tablet.rs`, short side ≥ 600 pt)

| Mode | Spec |
|---|---|
| Split | 2 apps, ratios 50/50, 33/67, 67/33 (landscape) or 50/50 (portrait). Divider 10 pt with a 4x36 pt grip, drag snaps to ratios with spring (0.3, 1.0); dragging past 15 % closes that side. Uses `glaze-wm` tiling with tiled_* states. |
| Slide-over | one 375 pt column floating at left or right, 12 pt inset, own mini home bar; swipe it off-edge to stash (4 pt tab remains). |
| Floating | up to 4 resizable windows on a `glass.regular` stage, corner resize handles 32 pt, min 320x320 pt; reuse `glaze-wm` stacking. |
| Entry | drag an icon from the dock up into the app area: left/right 25 % zones split, centre floats, edge column slides over; or the ··· handle on top of each app. |
| Keyboard + trackpad attached | pointer appears; user may switch this screen to the Desktop profile (convergence single-output mode). |

### 4.6 On-screen keyboard (`glaze-keys`)

Phone portrait key geometry (390 pt wide reference, scales with width):

| Item | Spec |
|---|---|
| Rows | predictive row 44 pt; 4 key rows 46 pt each with 10 pt gaps; bottom spacing 6 pt; total 244 pt + home-bar band. Landscape 172 pt keys area. |
| Key | width (W − 2·4 − 9·6)/10 ≈ 32.8 pt, radius 8, `glass.thick` background, keys `paper`-tinted with level-1 hard offset (identity). |
| Balloon | on touch-down: preview 1.4x key width, 56 pt tall above the key, Display-weight glyph; hides 80 ms after up. Edge keys' balloons shift inward. |
| Long-press | 350 ms → accent strip (CLDR exemplar characters); slide to pick. |
| Hit model | dynamic target resizing: key hit areas grow up to 30 % toward keys with high next-char probability (from the language model); visual stays fixed. |
| Space bar | long-press 300 ms → cursor mode: keys fade to 0.2 α, 1 char per 12 pt horizontally, 1 line per 24 pt vertically, sent as arrow keys via `zwp_virtual_keyboard_v1` (input-method-v2 cannot move the cursor). |
| Predictive row | 3 slots; middle = best. Uses text-input-v3 `surrounding_text`; preedit via `set_preedit_string`; autocorrect on space/punctuation, one backspace reverts. Disabled when `content_purpose` is password/PIN or `content_hint` has `sensitive_data`. |
| Language model | `glaze-predict`: Hunspell dictionaries (Debian `hunspell-*`) + unigram/bigram counts, user n-grams in `~/.local/share/glaze/keys/` (local only, clearable in Settings). |
| Emoji | panel 7 cols x 4 rows paged, 40 pt cells, categories bar, recents, search by CLDR annotations; font `fonts-noto-color-emoji` (OFL). Skin-tone long-press. |
| Layouts | from XKB names (`us`, `es`, `de`…), numeric, phone, email (`@`, `.`), URL (`/`, `.com`) keyed by `content_purpose`. |
| Haptics / sound | `keyboard-key-pressed` on touch-down (feedbackd), off with silent mode. |
| Show / hide | layer-shell bottom, exclusive zone; apps receive configure with the reduced area at the same spring as the keyboard (`kbd` 0.38, 1.0) so the field never jumps twice. Hidden when a physical keyboard is present (convergence §4). |

**Text selection and loupe.** Selection UI lives in the app, not the OSK. GTK4 already has touch selection handles and a magnifier; Glaze apps use `glaze-paper::Loupe`: 120x40 pt capsule, 1.25x magnification, 54 pt above the finger, `glass.thin` ring, follows the finger with spring (0.12, 1.0), appears after 150 ms hold, edit menu (Cut/Copy/Paste/Select all) as a pill above the selection on lift. Qt and other toolkits keep their own.

---

## 5. Motion system

### 5.1 Springs

`glaze-design::motion` today has critically damped springs only. Add `SpringParams { response, damping_ratio }` with the analytic solution, shared by compositor and shell:

- ω₀ = 2π / response, ζ = damping ratio, k = ω₀², c = 2ζω₀ (unit mass).
- ζ < 1: x(t) = x* + e^(−ζω₀t)(A cos ω_d t + B sin ω_d t), ω_d = ω₀√(1−ζ²), A = x₀ − x*, B = (v₀ + ζω₀A)/ω_d. ζ = 1: existing closed form.
- Settled when |x − x*| < 0.5 physical px (or 0.001 normalised) and |v| < 0.5 px/frame-equivalent.
- Retarget keeps (x, v): **every animation is interruptible**; a tap during an open reverses it from the current state, no restart.
- Gesture handoff: v₀ = finger velocity / travel distance (normalised units). Velocity = least-squares slope over the last 100 ms of touch samples (≥ 3 samples).

| Token | (response, ζ) | Overshoot | Use |
|---|---|---|---|
| `default` | 0.35, 1.0 | 0 | most UI |
| `open` | 0.46, 0.86 | 0.5 % | app open from icon (shared-element rect morph) |
| `close` | 0.40, 0.90 | 0.15 % | to icon / switcher, back |
| `sheet` | 0.50, 0.70 | 4.6 % | notifications, Quick deck release (visible settle) |
| `page` | 0.42, 1.0 | 0 | page snap, scrub |
| `press` | 0.22, 0.70 | 0 | touch-down: icons scale 0.92, sliders 1.04 |
| `reflow` | 0.32, 0.82 | 1 % | edit-mode neighbours |
| `ember` | 0.45, 0.76 | 2.5 % | Ember shape |
| `kbd` | 0.38, 1.0 | 0 | keyboard + app resize |
| `rotate` | 0.45, 1.0 | 0 | rotation |
| `folder` | 0.42, 0.70 | 4.6 % | folder open and close |
| `unlock` | 0.55, 0.90 | 0.15 % | lock screen to home |
| `recents` | 0.45, 0.88 | 0.3 % | switcher entry, card snap, dismiss |

`[motion] speed` scales response; `style = snappy` 0.65x; reduced motion: all springs instant, open/close become a 150 ms crossfade (orientation only), no jiggle, no parallax, no Ember overshoot.

### 5.2 Haptics hooks

`raku-core::haptics::Haptic { Selection, Light, Medium, Heavy, Snap, Success, Warning, Error }` → feedbackd D-Bus `org.sigxcpu.Feedback.TriggerFeedback` with events from a Taoci feedback theme `/usr/share/feedbackd/themes/taoci.json` **(verify event names against the feedbackd theme spec)**. Fired on threshold crossings (gesture commit, slider detents, page scrub, edit-mode enter), never on every frame. Compositor gestures send through a non-blocking channel to a D-Bus worker thread; target ≤ 10 ms from crossing. Off in silent mode or Settings.

### 5.3 Rubber-banding and projection

- Rubber band: `f(x) = (1 − 1/(x·c/d + 1))·d`, c = 0.55, d = viewport dimension along the axis; release springs back with (0.40, 1.0).
- Projection (where a fling would stop): `x_end = x + v·r/(1 − r)` with v in pt/ms; r = 0.998 (normal, ≈ v·499 ms) for pages and lists, r = 0.99 (fast, ≈ v·99 ms) for the switcher deck.

### 5.4 Shared-element app open and close (compositor, `mobile/launch_anim.rs`)

Inputs: icon rect I = (iₓ, i_y, i_w, i_h) and corner r_i = 0.225·i_w from the shell (§7.3 `launch_origin`), target S = (0, 0, W, H) with r_s = R_d, spring progress p ∈ [0, ~1.005].

| Quantity | Formula |
|---|---|
| Clip rect C(p) | (lerp(iₓ, 0, p), lerp(i_y, 0, p), lerp(i_w, W, p), lerp(i_h, H, p)) |
| Corner | r(p) = lerp(r_i, r_s, p); shape morphs superellipse n = 4.6 → rounded rect over p ∈ [0, 0.5] (SDF shader parameter) |
| Content scale | s(p) = C_w(p) / W (uniform; no stretching) |
| Content placement | x = C_x, y = C_y + (C_h − s·H)/2, size s·W x s·H, clipped to C (shows the app's vertical centre band early) |
| Icon glyph | drawn centred in C at constant size i_w, α_i = 1 − smoothstep(0, 0.35, p) |
| Splash | before the first client buffer: fill C with the splash colour (`X-Glaze-SplashColor` or the icon's main colour) |
| First buffer | toplevel matched by `xdg-activation-v1` token; content α = smoothstep over 120 ms wall time, independent of p |
| Home layer | scale lerp(1, 1.06, p) about the icon centre, α = 1 − smoothstep(0, 0.6, p); wallpaper scale 1 → 1.03 |

Close, finger-driven: g = clamp(dy / (0.5 H), 0, 1); card scale s = lerp(1, 0.40, g') with g' = rubber-banded g; card centre = (W/2 + 0.8·(f_x − f_x0), H/2 − 0.65·dy). On a Home release, animate with **four springs** seeded with the finger velocity: c_x, c_y (`close`), w (0.38, 1.0), r (0.38, 1.0); height follows the aspect blend h = w · lerp(H/W, i_h/i_w, q), q = (W − w)/(W − i_w), so the card curves into the icon. Icon not on the current page → target a 0.5 W rect at the page centre fading to 0. Reduced motion: crossfade only.

Never wait for the app: animation starts on touch-up; a slow app shows the splash at full size until its first buffer.

---

## 6. Performance plan (compositor on weak GPUs)

### 6.1 Targets and GPU tiers

| Tier | Detected by | Materials | Max Hz | Examples |
|---|---|---|---|---|
| T0 software | `GL_RENDERER` contains llvmpipe/softpipe, or pixman | `paper` only, pre-baked shadows | 60 | the VM, broken GPU stack |
| T1 low | microbench > 3 ms | cached-wallpaper blur; live materials blur a frozen backdrop snapshot taken on open | 60 | Mali-G31/G52, Pi 4 V3D 4.2, Adreno 5xx, virgl VMs |
| T2 mid | 0.8–3 ms | live blur at 1/4 res, backdrop re-blurred ≤ 30 Hz | 90 | Adreno 6xx (OnePlus 6, FP5), Pi 5 V3D 7.1, Intel Xe |
| T3 high | < 0.8 ms | live blur every frame | 120 | Adreno 7xx, Apple M-series bare metal (Asahi) **(verify)** |

Microbench: at startup, run `glass.regular` once on an offscreen output-size texture, median of 5, GPU timer query; cached in `~/.cache/glaze/gpu-tier.toml` keyed by `GL_RENDERER` + driver version. Runtime demotion: if frame p95 over 2 s > 0.9·budget, drop one material tier; promote back after 30 s under 0.6·budget.

Frame budgets:

| Refresh | Total | Compositor CPU | GPU (composition) | Margin |
|---|---|---|---|---|
| 60 Hz | 16.6 ms | ≤ 4 ms | ≤ 8 ms | ≥ 2 ms |
| 90 Hz | 11.1 ms | ≤ 3 ms | ≤ 6 ms | ≥ 1.5 ms |
| 120 Hz | 8.3 ms | ≤ 2 ms | ≤ 5 ms | ≥ 1 ms |

### 6.2 Damage tracking

- Keep Smithay `OutputDamageTracker` with stable element Ids (already the pattern in `render.rs`). New elements (materials, launch clip, cards) get stable Ids per surface.
- Material damage rule: damage below a material expands by its kernel extent (≈ 2^(n+1)·offset px at the start resolution) and invalidates the material rect; unchanged backdrop → reuse last blurred texture (no passes).
- Status bar clock: one damaged rect ≈ 60x20 pt per minute. Ember timer: its digit rect at 1 Hz only while visible.
- Skip rendering when the damage is empty (already done); no "full damage" on animation frames: transformed elements report their old + new bounding boxes.

### 6.3 Direct scanout

- Handheld fullscreen app with an opaque dmabuf buffer → primary plane, no composition (Smithay `DrmCompositor` plane assignment; `FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT | ALLOW_OVERLAY_PLANE_SCANOUT` **(verify names in Smithay 0.7)**).
- Status bar and home indicator: on an overlay plane when the hardware has one; otherwise the indicator auto-hides after 3 s in `fullscreen` or `wp_content_type_v1 = video|game` apps (touching the bottom band shows it), so the frame can go to scanout.
- `linux-dmabuf` v4 feedback with a scanout tranche for the fullscreen surface, so clients allocate plane-compatible modifiers.
- Not possible in the VM (shm clients, no planes): measured only on H1/H2. Metric `scanout_frames / frames` in the bench log.

### 6.4 Blur pipeline (`mobile/material/`)

1. Render the elements below the material's rect (+ kernel margin) into an offscreen `GlesTexture` at the start resolution (1/2 or 1/4; the blit's linear filter is the first downsample for free).
2. n down passes (5-tap dual-kawase), n up passes (8-tap), stopping at the start resolution; final composite upsamples bilinearly.
3. Shaders through `GlesRenderer::compile_custom_texture_shader`; one program for down, one for up, one for composite (tint, saturation matrix, grain, dither), uniforms per material.
4. Texture pool per output (no per-frame allocation); chain ≈ 1/3 of the start-res area. Region-limited: the dock processes a 1080x300 strip, not the screen.
5. Static path: cached blurred wallpaper (1/4 res) sampled directly.
6. T2 backdrop refresh decoupled from frame rate: blur re-run at most every 2nd frame at 60 Hz; the material keeps drawing the last blurred texture.

### 6.5 Texture atlas and caches

- Compositor `IconAtlas`: 2048² RGBA pages (16 MB each), rasterised with `resvg` (pure Rust) for the icons it needs (launch splash, switcher, Ember): ≤ 1 page per scale, LRU, key (icon path, size, scale, variant). Mask SDF and 9-slice shadows live in a 1024² "chrome" page.
- Switcher snapshots at 1/3 res: 360x780x4 ≈ 1.1 MB each, cap 8 (LRU, dropped on memory pressure via `memory.pressure` PSI).
- Shell (GTK) keeps its own icon textures via `glaze-cache`; sharing via dmabuf is a later optimisation, not required.

### 6.6 Animation on the compositor's loop

- Compositor animations step from the **target presentation time** of the frame being rendered (not wall clock at render start), via the existing time-based `anim::Tween`/springs: dropped frames skip ahead, never slow down.
- Shell-driven transforms (sheet reveal, Ember size) are sent as spring parameters + target through `glaze_shell_v1.animate_surface`, so the compositor runs them even if GTK is busy; GTK only redraws content.
- Gestures recognised in the compositor (`glaze-touch`) update transforms in the same loop iteration as the touch event.

### 6.7 Frame pacing, presentation time, input latency

- Serve `wp_presentation` (Smithay `PresentationState`) and send feedback from the DRM vblank (`on_vblank` in `backend/udev.rs`).
- **Render deadline scheduling** (replaces render-right-after-vblank): start = next_vblank − (EMA p95 of CPU+GPU render time + 1.0 ms). Cuts latency by up to one frame minus render time. Missed deadline: render at once, count `missed`.
- GPU time from `GL_EXT_disjoint_timer_query` where Mesa exposes it (freedreno, panfrost, v3d **(verify)**); else CPU fence wait time.
- Touch: libinput timestamps kept; compositor gestures **resample** the touch position to (target presentation time − 5 ms): interpolate between the two latest samples, or extrapolate linearly ≤ 8 ms (prediction), never further. Clients get raw `wl_touch` events unmodified, grouped by `wl_touch.frame`.
- Targets: touch-down to first presented frame in a compositor gesture ≤ 2 refresh periods + scanout (≤ 33 ms at 60 Hz, ≤ 20 ms at 120 Hz), measured as libinput event timestamp → presentation timestamp.
- Explicit sync `wp_linux_drm_syncobj_v1` on drivers that support it, to avoid implicit-sync stalls on Mali/Adreno **(verify Smithay 0.7 support)**.

### 6.8 Battery and frame-rate scaling

| State | Render policy |
|---|---|
| Idle, nothing changing | no render, no flips; panel self-refresh where the driver offers PSR |
| Clock only | 1 render/min, ~60x20 pt damage |
| Gesture, scroll, animation | max refresh (≤ 120 Hz) |
| Video (`wp_content_type_v1` video, or steady client cadence 24/25/30/50/60) | VRR (`VRR_ENABLED`) to a multiple of the cadence; otherwise the nearest fixed mode ≥ cadence |
| Low power mode / thermal `warm` | cap 60 Hz, materials demote one tier, Ember seconds off |
| Screen off | no frame callbacks to any client; Live task timers only via kernel timers in `glaze-service` |

- Hidden or fully occluded clients get xdg `suspended` (convergence §3) and frame callbacks ≤ 1 Hz; the GTK shell under a fullscreen app therefore stops its own animations.
- Wakeup budget, screen on and idle: compositor ≤ 2 wakeups/s, `raku` ≤ 1/min, `glaze-service` ≤ 2/s (poll already 500 ms per `decisions.md`). Measured with `perf stat -e 'sched:sched_wakeup'` per PID over 60 s.

### 6.9 Memory budget (phone 4 GB class)

| Item | Budget |
|---|---|
| Scanout buffers (3 x 1080x2340x4) | 30 MB |
| Blur chains (2 live materials) + cached wallpaper blur | 8 MB |
| Atlas pages (icons + chrome) | 20 MB |
| Switcher snapshots | ≤ 9 MB |
| Compositor heap (RSS excl. GPU) | ≤ 60 MB |
| `raku` shell RSS | ≤ 120 MB |
| `glaze-keys` RSS (dictionaries mmapped) | ≤ 40 MB |
| **Shell stack total** | **≤ 300 MB** |

### 6.10 Benchmark harness and frame-time gate

| Piece | Spec |
|---|---|
| Trace mode | `glaze-compositor --bench SCENARIO --bench-out frames.jsonl`; module `src/bench.rs`; in-process synthetic touch injection (deterministic) using `glaze-touch::synth` tracks. |
| Per-frame record | `{seq, scene, target_vblank_ns, render_start_ns, cpu_ms, gpu_ms, presented_ns, missed, damage_px, scanout, tier}` |
| Scenarios (`bench/scenarios/*.toml`) | `home-flick` (20 page flicks), `open-close` (20 cycles, 3 apps), `switcher-scrub`, `deck-pull`, `search-type` (40 keys), `kbd-type` (100 keys, balloon on), `rotate` (10), `idle-60s` |
| Scripts | `scripts/bench/run-vm.sh SCENARIO` (sync, run on tty2 via the M4 rig, fetch log), `scripts/bench/summarize.py` (p50/p95/p99, jank % = missed deadlines, longest stall, wakeups), `scripts/bench/gate.py --baseline bench/baselines/<device>.json --tolerance 0.10` |
| VM gate (`scripts/bench/ci-gate.sh`) | mobile VM head 828x1792 @2 (414x896 pt), T0 tier. Pass: p95 ≤ 16.6 ms for every interactive scenario, jank ≤ 5 %, `idle-60s` renders 0 frames after the first 1 s (± minute tick), key-press → preedit ≤ 30 ms, p95 regression ≤ 10 % vs baseline. 3 runs, median of p95. Aborts with exit 2 ("noisy host") when host load avg > 2. |
| Device gates | H2a (Adreno 630, 1080x2280@60): T2, p99 ≤ 16.6 ms, GPU p95 ≤ 6 ms with Quick deck open, scanout ≥ 95 % of frames for a fullscreen video. Pi 5 at 1080p: T2, same. |
| Evidence | Logs and summaries under `docs/screens/mobile/bench/`; gate output pasted in `PROJECT_STATUS.md` (rule: no claim without a run). |

---

## 7. Architecture

### 7.1 Crates and apps

| Crate / app | New or change | Portable? | Content |
|---|---|---|---|
| `glaze-design` | change | yes | `ThemeFamily::Glass`, material tokens, `SpringParams` + underdamped springs, rubber band, projection, `dynamic.rs` (OKLab k-means palette), typography scale. |
| `glaze-touch` | new (convergence D8) | yes | edge recogniser (moved from TilesDE), `home_bar.rs`, velocity tracker (LSQ), resampler/predictor, `synth.rs` tracks for tests and bench. |
| `glaze-dock` | new (convergence D2) | yes | unchanged plan. |
| `raku-core` | new (supersedes `glaze-shell-core::mobile`) | yes | home layout model + reflow solver, folders, widget placement, Shelf categoriser + frecency, search merge, edit-mode state machine, Live task model, haptics enum, config schema `mobile-home.toml`. |
| `glaze-keys-core` | new | yes | layouts, hit model with target resizing, `glaze-predict` (Hunspell + n-grams), emoji index. |
| `glaze-protocols` | new | yes | `glaze-shell-v1.xml` + generated server/client code (`wayland-scanner` crates). |
| `glaze-compositor` | change | Linux | touch seat, `policy/{handheld,tablet}.rs`, `mobile/{launch_anim,switcher,home_gesture,rotation}.rs`, `mobile/material/{blur,pool,tier}.rs`, `frame_sched.rs`, `bench.rs`, `wp_presentation`, text-input-v3/input-method-v2/virtual-keyboard globals, output transform. |
| `glaze-service` | change | core portable | `Widgets1`, `LiveTasks1`, `Focus1` D-Bus objects; search sources for settings/files. |
| `apps/raku` | new (GTK4 workspace like `apps/glaze-shell`) | Linux | home, Shelf, search, widgets, lock (`--lock`), notifications, Quick deck, Ember, status bar, pad page for docked mode. |
| `apps/glaze-keys` | new | Linux | GTK4 layer-shell OSK, `wayland-client` + `wayland-protocols-misc` for `zwp_input_method_v2` / `zwp_virtual_keyboard_v1`. |
| `glaze-paper` | change | Linux | `Loupe`, glass-aware widgets (`GlassSheet`, `MaterialRegion`) that call `set_material`. |
| `glaze-session` | change | portable | `[shell] handheld` choice, supervise `raku` + `glaze-keys`. |

### 7.2 Sharing with desktop and convergence

- One compositor, profiles from `convergence.md`: Handheld uses `HandheldPolicy` (phone) or `TabletPolicy`; Desktop uses today's `wm.rs` + `glaze-wm`. Raku touches no desktop code path: everything is behind the `WindowPolicy` trait and `[shell] handheld`.
- Dock event (`{"event":"profile","name":"desktop"}`): `raku` hides home/Ember, shows its **pad page** on the internal output (pad gestures are compositor-side, convergence §4); the Glaze desktop shell maps on the external output with Clay. Undock: the focused app becomes the Handheld app; home state is unchanged.
- Shared: theme roles and accent (one Taoci appearance store), notifications server and history, `glaze-service` registry/search/launch, session lock, `glaze-touch`, `glaze-dock`, frame scheduler and bench harness (desktop benefits from deadline scheduling too).
- Materials exist only in the Handheld profile; the Desktop profile keeps `decisions.md` "no blur" unless the user decides otherwise (O1).

### 7.3 Protocols

| Protocol | Role | Status in `glaze-compositor` |
|---|---|---|
| `zwlr_layer_shell_v1` | home, status bar, sheets, Ember, OSK | served |
| `ext_session_lock_v1` | lock screen per output | served |
| `zwp_text_input_v3`, `zwp_input_method_v2` (+ popup surface), `zwp_virtual_keyboard_v1` | OSK, prediction preedit, cursor keys | to add (Smithay 0.7 states exist) |
| `xdg_activation_v1` | launch token links icon animation to the new toplevel | to add |
| `wp_presentation` | frame pacing, latency metrics | to add |
| `wp_content_type_v1` | video/game detection for refresh and scanout | to add |
| `linux-dmabuf` v4 feedback, `wp_linux_drm_syncobj_v1` | scanout tranches, explicit sync | check / add |
| `wp_fractional_scale_v1`, `wp_viewporter` | scale | served |
| `ext_idle_notify_v1`, `zwp_idle_inhibit_manager_v1` | screen-off timer, video inhibit | to add |
| `ext_image_copy_capture_v1` | screenshots, screen record | to add |
| `ext_foreign_toplevel_list_v1` | window list for the shell | served |
| `ext_background_effect_v1` **(verify it exists upstream)** | standard blur request for third-party clients | later |
| **`glaze_shell_v1`** (private) | `launch_origin(app_id, token, rect, corner)`, `set_material(surface, region, tier, radius)`, `animate_surface(surface, prop, target, response, damping)`, events `gesture(kind, progress, velocity)`, `material_luma(surface, luma)`, `profile(name)` | new, `glaze-protocols` |
| xdg-desktop-portal | Settings (`color-scheme`, `accent-color`, `contrast`), Screenshot, ScreenCast, Notification, FileChooser (GTK impl) | Taoci portal backend (convergence §6) |

The control socket stays for tooling and tests; anything per-frame uses `glaze_shell_v1` (one Wayland connection, ordered with commits).

---

## 8. Roadmap

Mobile is milestone **M6** (`decisions.md` Q6): desktop priorities win, and phases GM0–GM1 only add portable crates or features behind the Handheld profile. Each phase ends with VM screenshots and scripted checks (`scripts/vm/shot.sh NAME mobile`), plus a `PROJECT_STATUS.md` entry.

| Phase | Content | Acceptance criteria |
|---|---|---|
| GM0 Decisions + portable core | ADR-00xx-raku-glass, ADR for `glaze_shell_v1`; `glaze-design` springs/rubber/projection/dynamic colour; `raku-core` layout + Shelf + edit FSM | `cargo test --workspace` green on macOS; spring tests (overshoot of `open` = 0.5 % ± 0.1, retarget keeps v); dynamic roles AA on all wallpapers; user answered O1. |
| GM1 Compositor prerequisites | convergence P0–P3 (touch, Handheld policy); `wp_presentation`, `frame_sched.rs`, `bench.rs`, `scripts/bench/*`, mobile VM head 828x1792 | `idle-60s` renders 0 frames; first VM baseline saved in `bench/baselines/vm-llvmpipe.json`; touch reaches a GTK4 app (`WAYLAND_DEBUG`). |
| GM2 Home + launch | `apps/raku` home grid, dock, pages, folders (paper tier); `glaze_shell_v1.launch_origin`, xdg-activation, splash, shared-element open/close | VM: tap icon → `foot` fullscreen with the clip animation (frame sequence captured); `open-close` p95 ≤ 16.6 ms at T0; app PID survives 20 open/close cycles. |
| GM3 Navigation | home-bar recogniser, switcher, quick switch, rotation, edge-back policy | Synthetic tracks: home, switcher, quick switch each recognised 20/20; rotation with `foot` keeps PID and re-configures within 250 ms; switcher close sends `xdg_toplevel.close`. |
| GM4 System surfaces | lock (`ext-session-lock`), notifications banners/centre, Quick deck with real backends, Ember + `LiveTasks1` | Lock/unlock 20 cycles, wrong PIN rejected; `notify-send` banner shows; Wi-Fi toggle changes `nmcli radio wifi`; `gdbus call ... LiveTasks1.Start` timer counts down with 0 app wakeups. |
| GM5 Keyboard | `glaze-keys` + core, text-input-v3/input-method-v2/virtual-keyboard | Type "hello world" in a GTK4 entry via synthetic taps; prediction offers the word after 3 letters; space-bar cursor moves 5 chars; password field shows no predictions; `kbd-type` key→preedit ≤ 30 ms. |
| GM6 Materials | blur pipeline, tiers, microbench, cached wallpaper blur, vibrancy events; first real GPU (H1 x86 iGPU, then H2a OnePlus 6) | VM auto-selects T0 (paper) with no visual errors; H1/H2a select T2; Quick deck open GPU p95 ≤ 6 ms on H2a; screenshots light/dark/dynamic. |
| GM7 Widgets, Shelf, search, edit | `Widgets1` timelines, stacks, Shelf categories, pull-down search, jiggle mode | Widget timeline swaps entries on time with app stopped; search first results ≤ 100 ms in VM; drag icon across pages and into a folder, layout persists after restart. |
| GM8 Tablet | `TabletPolicy`: split, slide-over, floating; dock drag entry | VM tablet head 1280x800 landscape: two `foot` windows split 67/33 via divider drag; slide-over stash/restore; all PIDs stable. |
| GM9 Device hardening | direct scanout, 90/120 Hz, VRR/video cadence, PSR, explicit sync, battery soak | H2a: fullscreen video ≥ 95 % scanout frames; idle wakeups within §6.8; 1 h screen-on idle battery drop measured and recorded; 50 dock/undock cycles (convergence P7) with Raku as handheld shell. |

---

## 9. Risks

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| User keeps "no blur" for all of Glaze (O1) | medium | Glass loses its signature | Paper tier is a complete design (tints, grain, hard offsets); Glass is additive per tier. |
| Live blur too slow on T1/T2 Mali/V3D | high | jank in Quick deck | cached wallpaper blur, frozen backdrop on T1, ≤ 30 Hz backdrop refresh, runtime demotion, budget gate on devices. |
| All VM numbers are llvmpipe; real GPU behaviour unknown until H1/H2a | certain | late surprises | tiers keyed by microbench, not names; device gates in GM6/GM9 before any perf claim. |
| GTK4 on llvmpipe too slow for 60 Hz home paging at 828x1792 | medium | home jank in VM | compositor-side transforms for gestures; GTK renders only content; fall back to page-texture snapshot during flicks. |
| Smithay 0.7 API gaps (plane flags, syncobj, presentation, custom shader offscreen) | medium | scheduling/scanout delayed | (verify) items listed; keep Smithay bump in a separate ADR; features degrade (no scanout = composite). |
| input-method-v2 limits (no cursor move, popup placement) | known | weaker cursor/selection UX | virtual-keyboard arrow keys; loupe in apps (GTK native, `glaze-paper::Loupe`). |
| Third-party apps ignore accent/dark portal or render tiny on phones | high | inconsistent look | convergence form-factor hints and compat scaling; their icons show as shipped. |
| Look reads as a copy of Pixel, iOS or a CN skin (trade dress) | medium | legal and identity | own icon drawings (style borrowed, no shapes traced), own names, no vendor fonts, glyphs, logos or wallpapers; design review against this list per phase. |
| Two handheld shells (TilesDE + Raku) double maintenance | high | slower progress | shared compositor policy, touch, dock, services; shells contain only UI; one default chosen by the user. |
| RAM on 4 GB phones with GTK shell + OSK + docked desktop shell | medium | OOM kills | budgets §6.9 measured in GM9; drop warm-hold of the desktop shell (convergence §2). |
| feedbackd event names / device support vary | medium | no haptics | haptics optional; Taoci theme file; silent fallback. |
| Bench noise on the Mac host (other agents building) | high | flaky gate | 3-run median, load-avg abort (exit 2), 10 % tolerance, baselines per host. |

## 10. Open decisions for the user

| # | Question | Default if unanswered |
|---|---|---|
| O1 | Allow blur (Glass materials) in the Handheld profile only? | Paper tier only until answered. |
| O2 | Default handheld shell on new installs: TilesDE or Raku? | TilesDE (it exists), Raku selectable. |
| O3 | Ember merged with a camera cutout on devices that have one? | Yes, when the device TOML gives `cutout_rect`. |
| O4 | Weather widget network access (opt-in provider)? | Off; no provider chosen. |

---

## 11. Mockup-derived values (normative for code; added with `docs/design/mockups/`)

The mockups in `docs/design/mockups/` (design mockups, not product screenshots) needed values this document did not fix. They are fixed here so code and mockups share one source. `tokens.css` mirrors this section. Reference phone: 390x844 pt. Tablet reference: 834x1194 pt.

### 11.1 Materials as CSS (mockups only)

The compositor uses the kawase parameters in 1.2. Mockups approximate each tier with a Gaussian: `ultrathin` σ 8 pt, `thin` 14, `regular` 22, `thick` 32 (pt = CSS px), saturation and tint α as in 1.2, tint colour `material_tint`, 1 pt `glaze_rim` inner top line, 3 % grain. Wallpaper-only backdrops (Shelf, folder, switcher, search) use the cached-wallpaper blur σ 22 plus 12 % ink dim (folder 28 %). Secondary text on glass is ink at α 0.74 (not `text_secondary`) to keep ≥ 4.5:1 over the wallpaper.

### 11.2 Phone geometry (390x844)

| Item | Value |
|---|---|
| Safe area | top 47, bottom 34 (home-indicator band) |
| Status bar | 47 zone; time left at x 28, y 18, Callout-weight 16/22 600; right cluster (signal 18x12, Wi-Fi 17x12, battery 27x13, 6 gap) ends at x 362 |
| Home indicator | 134x5, radius 2.5, 8 from bottom (4.1) |
| Home grid | margin 24, cell width 85.5, icon 60, label 12/16 at icon + 6, row pitch 92, first row y 64 |
| Widget (phone) | small 165x165 (2x2), medium 342x165 (4x2), large 342x349 (4x4); radius 22; height = rows·92 − 19; pair gap 12; `glass.thin`, level-1 shadow, text `text_primary` |
| Widget stack rail | 4 pt dots, 10 pt pitch, 10 pt from the right edge, vertically centred |
| Page dots | y centre 664; 6 pt dots, 9 pt pitch (3 pages: home 1, home 2, Shelf) |
| Search pill | 112x36, radius 18, `glass.thin`, y 683, centred; opens Search (2.4) |
| Dock | 366x92 at x 12, y 731 (bottom 823), radius 32; slots 84.5 wide from x 26; icon 60 centred, top inset 16 |
| Folder open | panel 300x300 centred at x 45, y 272, radius 32, `glass.thin`; grid pad 20 x, 18 top, row pitch 88, 3 cols; title Title 2 44 above; page dots 18 below |
| Shelf | field 342x44 at y 64, radius 22; category tile 161x161, radius 22, pitch x 181, y 200; tile pad 15, icon 60, gap 11; 4th slot = 60x60 mini-grid of 27 pt icons (gap 6); label Footnote 13/18 below tile |
| Notification card | 358x80, x 16, radius 22, icon 32 at (12, 12), title Headline at x 54, body Footnote 2 lines; stack step 8 pt (inset 8 per side) |
| Lock | date Headline y 64 centred; Hero clock top y 90; stacks start y 404, pitch 96, gap 12; torch/camera 50x50 circles at x 40 / 300, y 736 |
| Quick deck | margin 30, module 72, gap 14, first row y 70; connectivity and media 158x158; sliders 72x158; 1x1 modules 72x72 radius 22; active module fill `accent`, glyph `accent_text` |
| App switcher | card 281x608 (0.72 W), pitch 234 (0.60 W), depth scale 1 − 0.05·|i|, card top 150, radius 28, title row (icon 32 + Headline) 44 above card |
| Search | field 358x44 at (16, 59), radius 22, `glass.thick`; section label Caption 24 pt; result rows 56 pt; keyboard anchored to bottom |
| Ember | compact 126x36 at x 132, y 8; fill `#141210` |

### 11.3 App chrome (paper tier)

| Item | Value |
|---|---|
| Background | `paper` `#F5F2EA` light, `#1E1B18` dark; raised sheet `#FBF9F4` (dark `#2B2926`) with level-1 shadow |
| Large title | Large title style at y 91 (baseline row under a 44 pt nav row), x 24; right nav button 48x44 at x 318 |
| Search field | 342x40, radius 20, fill ink 8 % |
| Grouped list | radius 22, row 52 (hit target ≥ 48 kept), solid icon 30 pt in its own colour, no plate, separator inset to text start |
| Tab bar | 56 high at y 754 + 34 home band, raised paper, 1 pt top separator; icon 24 + Micro label; active tint `accent` |
| FAB | 64 circle, `accent`, level-3 shadow, 22 pt right margin, y 678 |
| Phone keypad | keys 78 circles, x pitch 102 (margin 54), y pitch 92 from y 224; call key 78 green `#3FA76A` |
| Calculator | dark scheme, keys 76.5 circles, gap 12, margin 24, 5 rows ending y 800; operator keys `accent` dark-scheme tone |
| Terminal | dark scheme, mono 13/18 (`DejaVu Sans Mono`), extra-key row 32 high at y 766, keys 44 wide, pitch 48.5 |
| Camera | viewfinder placeholder y 47–567, shutter 72 ring (4 pt stroke, 56 fill), side buttons 56 |

### 11.4 Keyboard resolution (4.6 table was inconsistent)

Total keys area is 244 pt: predictive row 44, 10 gap, 4 key rows at pitch 46 (key height 36, vertical gap 10), 16 bottom. Home-bar band 34 pt below, so the glass sheet is 278 pt tall (top y 566 on the reference phone). Horizontal gap 6, edge 4. Row 2 (9 keys) is centred (x 23.4). Row 3: shift and backspace 52.2 wide. Row 4: `123` 52.2, emoji 40, return 80, space takes the rest. Key fill `#FBF9F4` α 0.92 (special keys ink 16 %), 1.5 pt warm offset, glyph 22/26. Balloon 1.4x key width, 56 tall, 4 above the key, glyph 32/36 600.

### 11.5 Tablet portrait (834x1194)

Status bar 32 pt (time x 48, icons end x 786). Margin 48, 6 cols (cell 123), icon 72, label 13/18, row pitch 160, first row y 80. Widgets: medium 4x2 (486 wide), small 2x2 (240 wide), height 2·160 − 12, radius 24. Dock: 10 slots at pitch 74 (7 pinned + 22 pt divider + 3 recents), icon 60, pad 14, height 92, radius 32, bottom 21 above the screen edge. Search pill and 3 page dots sit 12 and 30 above the dock.

### 11.6 Mockup status

Fonts in the older mockups (Inter, Source Serif 4) are not installed on the authoring host; mockups fall back (Helvetica Neue, Georgia). Metrics (pt sizes, line heights, tracking) are exact; glyph shapes differ. Icon art is original (`build.py`), wallpaper `wallpaper.svg` is original ("Tidepool").
