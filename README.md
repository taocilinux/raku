# Raku

Phone and tablet shell for Taoci GNU/Linux. Independent of GlazeDE; own tokens
and crate dependencies.

- `docs/design.md`: design and optimisation plan
- `docs/mockups/`: design mockups (not product screenshots)
- `crates/raku-core`: portable, GTK-free core with no UI dependencies:
  - home layout model + first-fit reflow solver, pages, folders, widget
    placement, versioned `mobile-home.toml`
  - Shelf app library: desktop-category mapping + frecency
  - edit-mode (jiggle) state machine
  - motion: analytic springs, rubber band, projection
  - dynamic colour from wallpaper (OKLab k-means)
  - own Glaze Glass theme tokens + WCAG contrast
  - haptics event enum
  - built-in app logic (apps, navigation, calculator, clock) + atomic storage

Build order (`docs/design.md`): **daily-use first, then iOS-style polish**.
Phase **GM0** portable core; see the roadmap for GM1–GM9.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
