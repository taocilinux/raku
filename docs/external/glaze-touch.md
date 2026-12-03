# External spec: `glaze-touch` crate (glaze)

Source: `docs/design.md` §6.7, §7.1; convergence D8 §6; GM1. **External —
new crate `glaze/crates/glaze-touch`, no Smithay dependency, portable,
unit-tested on macOS.** TilesDE's `compositor/src/gesture.rs` +
`protocol.rs` move here unchanged in behaviour ("the 6 moved recogniser
tests"). Raku depends on it only through `glaze-compositor`; Raku itself
stays `glaze`-independent.

## API surface

```
glaze-touch
  edge recogniser   // moved from TilesDE: Gesture, Edge, Verdict, Recognizer
  home_bar.rs       // home-indicator band recogniser (GM3 home-bar)
  velocity.rs       // velocity tracker (least-squares regression)
  resample.rs       // resampler/predictor (§6.7 numbers)
  synth.rs          // synthetic tracks for tests + bench
```

### Edge recogniser (TilesDE parity, portable, logical pt, post-rotation)

- `Gesture { Home, Switcher, Back, Shade, QuickSettings }`, names
  `home|switcher|back|shade|qs`.
- `Edge { Bottom, Top, Left, Right }`.
- `Verdict { Pass, Consume, Fire(Gesture) }`; a touch starting inside the
  edge band is **consumed** (never reaches the client); all other touches
  pass through untouched.
- Policy (original, iOS/Android-like): bottom-edge swipe up fast → Home;
  slow/held → Switcher; top-edge down → Shade (right third → QuickSettings);
  left/right edge inward → Back.
- Raku naming (`docs/design.md` G6) does not change gesture names on the
  wire. Home-bar band = 34 pt home-indicator band (§11.2/§11.4).

### Home bar (GM3; produced here, consumed by Raku `raku-core::nav`)

- bottom-edge recogniser emitting progress + velocity; quick switch;
  fast-up vs slow-up distinction; release decisions returned, not acted.
- **In-repo portable reference**: `raku-core::nav::homebar::HomeBar`
  (exact thresholds + precedence; synthetic tracks `nav::synth`;
  home/switcher/quick-switch recognised 20/20; cancel `(0.32,1.0)`;
  band 24 pt; pill 134x5@8; home `v_y<-800`/`dy>0.25H & v_y<300`;
  switcher `dy>0.12H`+`|v|<150`x`120ms`; quick-switch `|dx|>40 &
  |dx|>2|dy|`; velocity LSQ 100 ms `>=3`). Production `glaze-touch`
  recogniser must match; GM3 contract `docs/external/gm3-navigation.md`.

### Velocity tracker

- least-squares (LSQ) velocity over a sliding window; deterministic;
  used for fling + projection (`raku-core::motion::project` consumes
  velocity; Raku's own portable motion is separate).

### Resampler / predictor (§6.7, `docs/external/frame-sched.md`)

- compositor gestures only; resample to `target_presentation_time - 5 ms`;
  interpolate between two latest samples; extrapolate linearly ≤ 8 ms;
  never further; raw client events unmodified.

### `synth` tracks

- deterministic synthetic touch tracks for tests + `bench`
  (`docs/external/bench.md`); scenario `track` names in
  `bench/scenarios/*.toml` refer to `synth` track names; no wall-clock;
  no randomness; produce identical event streams every run. JSON protocol
  compatibility with TilesDE `compositor/src/protocol.rs`
  (`touch`/`swipe` commands) kept as fallback (convergence §7 note).

## Compositor integration

`glaze-compositor` `input.rs`: emit facts (`docs/external/convergence-p0-p3.md`
P2); libinput device classification (`ID_INPUT_TOUCH*`, `ID_INPUT_MOUSE`,
`ID_INPUT_TABLET`, `ID_INPUT_TOUCHPAD`, `ID_INPUT_TOUCHSCREEN`, keyboards;
ignore built-in keys: non-USB/BT parents, `gpio-keys`, `pm8941_pwrkey`,
`*-resin`, `Power Button`, per-device TOML), switch events `SW_TABLET_MODE`,
`SW_DOCK`, `SW_LID`, `SW_LID`, device add/remove facts. Touch seat feeds
both `wl_touch` passthrough and `glaze-touch` recogniser.

**Acceptance:** recogniser unit tests (6+ moved from TilesDE) pass on
macOS; P2 acceptance in `docs/external/convergence-p0-p3.md`.
