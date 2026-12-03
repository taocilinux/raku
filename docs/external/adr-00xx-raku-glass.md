# External spec: ADR-00xx-raku-glass + Glass family

Source: `docs/design.md` §0 G3, §1.1/§1.2, §10 O1, §8 GM0; `convergence.md`
D1. **External — ADR + `glaze-design` change in `glaze`; `docs/adr/`.
Nothing in this repository.** Raku is standalone with own tokens; the
in-repo equivalent already exists (`raku-core::theme`, paper fallback;
`raku-core::dynamic`, OKLab palette; GM0 done).

## Requirement

- **ADR-00xx-raku-glass**: allow **blur** in **Handheld profile only**
  (convergence D1; `docs/design.md` O1; materials only in Handheld §7.2);
  new theme family **Glaze Glass** `ThemeFamily::Glass` in `glaze-design`
  (`Clay`/`Classic` desktop unchanged; `decisions.md` "no blur" desktop);
  mobile-only; **requires user approval**.
- **Open decision O1** (`docs/design.md` §10): *"Allow blur (Glass
  materials) in the Handheld profile only?"* **Default if unanswered:
  Paper tier only** until answered (`docs/design.md` §10; §1.2 G3). GM0
  acceptance "user answered O1" **cannot be satisfied inside this
  repository**; recorded external. GM1 does not require blur; GM6 gated.
- **Every Glass surface has an opaque `paper` fallback that is the
  default on software rendering** (G3); T0/llvmpipe auto-selects `paper`
  `#F5F2EA`/`#1E1B18`, no visual errors (GM6; VM T0 GM1 bench still valid
  independent of blur); `reduced_effects` → paper (§1.2); runtime
  demotion + `material_tint`, `text_primary`, `text_secondary`, `accent`,
  `accent_text`, `separator`, `glaze_rim` values §1.1/§11; no Apple
  assets/fonts/glyphs; original; warmth harmonisation §1.1; serif
  numerals; grain + dither; no copying vendor curves (mask n=4.6 §1.3;
  `docs/design.md` §9 legal note).
- `glaze_shell_v1.set_material` + `material_luma` need `glaze-protocols`
  (`docs/external/glaze-shell-v1.md`); GM6. 
- `org.freedesktop.appearance` `accent-color`/`color-scheme` via Taoci
  portal backend §1.1; `scheme light|dark|auto`, hysteresis sensor /
  sunrise table §1.1; GM6.

**Raku in-repo already provides portable equivalents** (`raku-core::theme`
tokens + WCAG, `raku-core::dynamic` OKLab k-means wallpaper palette
tested AA on shipped PNGs + 200 random, paper fallback, haptics) — these
do not replace the external ADR/family.

**Not implemented in this repository; user approval O1 pending.**
