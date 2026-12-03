# External spec: GM6 Materials

Source: `docs/design.md` §0 G3, §1.1, §1.2, §1.3, §6.1, §6.2, §6.3,
§6.4, §6.5, §6.8, §7.3, §10 O1; `docs/external/adr-00xx-raku-glass.md`.
**External — `glaze-compositor` (material pipeline + frame scheduler +
damage + scanout + bench), `glaze-protocols`, `glaze-design`, `glaze-
session`, Taoci; not implemented in this repository.** Raku stands
alone: own tokens (`raku-core::theme`, `raku-core::material`,
`raku-core::dynamic`), no `glaze-design` dependency (G3). Portable
model tested; **no claim without a run** (`docs/external/bench.md`,
`mobile-vm.md`; GPU numbers `(est.)`/`(verify)` in §1.2/§6.1).

**O1** open decision: allow blur in Handheld only? **Default paper tier
until answered** (§10). **Every Glass surface has an opaque `paper`
fallback that is the default on software rendering** (T0 /
`reduced_effects`, §0 G3, §6.1). GM6 cannot be "done" without user
answering O1 (as GM0 notes).

GM6 in-repo (this repository, tested): `raku-core::material`
(`MaterialTier`, `BlurSpec`, GPU `GpuTier`, `adjust_tier`, `Vibrancy`,
cached-blur key, budgets), `raku-core::theme` Glass palette + WCAG,
`raku-core::dynamic` OKLab k-means + roles + AA gate (GM0), paper
fallback. Everything below external.

## 1. `glaze_shell_v1.set_material` (`glaze-protocols`, `glaze-compositor`)

- `set_material(surface, region, tier, radius)`; tier
  `ultrathin|thin|regular|thick|paper`; `paper` opaque default;
  compositor draws blurred backdrop + tint + saturation + grain behind
  declared region; **GTK transparent there**; **Handheld-only**; O1;
  GM1 needs nothing. One Wayland connection ordered with commits.
  `docs/external/glaze-shell-v1.md`.
- `material_luma(surface, luma)` event; 1x1 last-mip mean; **≤4 Hz**;
  **0.08 L hysteresis**; shell picks light/dark label set (α0.88/0.60/
  0.35) (`raku-core::material::Vibrancy`).
- `animate_surface` springs; `ext_background_effect_v1` later
  (**verify** upstream); standard blur request third-party.
- Glass theme `ThemeFamily::Glass`, `glaze-design` Glass tokens, paper
  fallback; ADR-00xx-raku-glass + user **O1** (`docs/external/
  adr-00xx-raku-glass.md`, `glaze-design`). GM0 external.

## 2. Blur pipeline (`glaze-compositor mobile/material/`, `mobile::material::{blur,pool,tier}`)

§6.4 + §1.2 tier table (`raku-core::material::blur_spec`; **est.
texel-fetch costs §1.2 `(est.)`, verify on device**):

1. Render elements below material rect (+ kernel margin) to offscreen
   `GlesTexture` at start resolution (1/2 or 1/4; linear filter first
   downsample free).
2. `n` down (5-tap) + `n` up (8-tap) dual-kawase passes stopping at
   start res; final bilinear upsample.
3. `GlesRenderer::compile_custom_texture_shader`; one down/one up/one
   composite (tint, saturation matrix, grain, dither); uniforms/material.
4. Texture pool per output (no per-frame alloc); chain ≈1/3 start-res;
   region-limited.
5. **Static path**: cached blurred wallpaper 1/4 res
   (`~/.cache/glaze/blur/<hash>.png`, SHA-256 wallpaper, per
   wallpaper/size/tier) sampled with parallax UV; zero per-frame blur
   (`raku-core::material::cached_blur_path`, `CACHED_BLUR_RESOLUTION_
   DIVISOR=4`).
6. **T2**: backdrop refresh decoupled; blur ≤ every 2nd frame 60 Hz;
   `T2_BACKDROP_REFRESH_HZ=30`. **T1 frozen backdrop snapshot on
   open**. **T0 paper**.

Tiers (§1.2 `raku-core::material::blur_spec`): `ultrathin` 2it/2.0/1-2
α0.18 sat1.35 g2; `thin` 3/2.5/1-2 α0.30 1.45 g3; `regular` 3/3.5/1-4
α0.45 1.50 g3; `thick` 4/3.5/1-4 α0.62 1.40 g3; `paper` none α0.94
grain-set. Final composite blurred·saturation + tint + **3 % grain**
(pre-tiled 256² `scripts/gen-textures.py`, `texture.rs` external) +
**±1/255 dither**. **Live blur ≤25 % frame; ≤2 live materials/frame.**

## 3. GPU tiers + microbench + runtime demotion (`glaze-compositor`, §6.1)

- T0 software `GL_RENDERER` llvmpipe/softpipe/pixman; **paper only**;
  pre-baked shadows; 60 Hz. T1 `>3 ms`; cached-wallpaper blur; frozen
  backdrop; 60. T2 `0.8–3`; live 1/4, ≤30 Hz; 90. T3 `<0.8`; live every
  frame; 120. `raku-core::material::GpuTier`.
- Microbench at startup: `glass.regular` once on offscreen
  output-size; **median 5; GPU timer query** `GL_EXT_disjoint_timer_
  query` (**verify** freedreno/panfrost/v3d; else CPU fence); cached
  `~/.cache/glaze/gpu-tier.toml` keyed `GL_RENDERER`+driver.
- **Runtime demotion**: frame p95 2 s `>0.9·budget` → drop one material
  tier; promote after **30 s** `<0.6·budget`. (`adjust_tier`.) Frame
  budgets §6.1 (60/90/120 Hz). **GPU time** `GL_EXT_disjoint_timer_
  query`/fence; `wp_presentation` `docs/external/wp-presentation.md`.
- **GM6 acceptance**: VM auto-selects **T0 paper** no visual errors;
  **H1/H2a select T2**; **Quick deck open GPU p95 ≤6 ms H2a**;
  screenshots light/dark/dynamic; `docs/external/bench.md`. Not
  verifiable in this repository. First real GPU H1 x86 then H2a OnePlus
  6 (§9).

## 4. Damage tracking (`glaze-compositor`, §6.2)

- `OutputDamageTracker` stable element ids; materials stable ids;
  **damage below material expands kernel `~2^(n+1)·offset` at start
  res** + invalidates material rect; unchanged backdrop reuse last
  blurred; **no full-damage on animation**; transformed elements old +
  new bbox; **skip empty damage**; clock rect ~60x20/min; Ember digit
  1 Hz; status bar etc.

## 5. Direct scanout (`glaze-compositor`, §6.3, GM9; listed §6.3)

- Handheld fullscreen opaque dmabuf → primary plane; `FrameFlags::
  ALLOW_PRIMARY_PLANE_SCANOUT | ALLOW_OVERLAY_PLANE_SCANOUT`
  **(verify Smithay 0.7)**; status bar + home indicator overlay plane
  or auto-hide 3 s fullscreen/`wp_content_type_v1`; `linux-dmabuf` v4
  scanout tranche; `wp_linux_drm_syncobj_v1` **(verify)**. Not VM
  (shm, no planes); metric `scanout_frames/frames`. **GM9**; here
  context for materials-on-scanout interaction. `docs/external/
  wp-presentation.md`, `frame-sched.md`, `bench.md`.

## 6. Dynamic colour (GM0 in-repo + portal external)

- `raku-core::dynamic` OKLab k-means k=8 k-means++ fixed-seed 10
  iter; box-downsample 112²; seed chroma/area + Taoci warmth; tonal
  ramp; roles; **WCAG AA gate**; **cached SHA-256 `~/.cache/glaze/
  dyncolor/`**; ≤30 ms/Cortex-A72 `(verify)`. (`docs/design.md` §1.1.)
- **Publish `org.freedesktop.appearance accent-color` + `color-scheme`
  via Taoci settings portal** (`xdg-desktop-portal`, convergence §6,
  GTK follows). **External.** `Palette::glass` static fallback.
- Scheme `light|dark|auto`; auto `iio-sensor-proxy` `LightLevel`
  hysteresis (dark <15 lux 60 s, light >60) else sunrise/sunset table
  (no network/geoclue default); wallpaper variants; crossfade 400 ms.
  External sensor/portal. `material::GpuTier` paper default.

## GM6 VM acceptance (external; no claim without a run)

VM T0 paper auto-select no visual errors; H1/H2a T2; Quick deck GPU
p95 ≤6 ms H2a; screenshots light/dark/dynamic; O1 answered; ADR; not
verifiable in this repository.
