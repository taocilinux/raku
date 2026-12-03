# External spec: GM3 Navigation

Source: `docs/design.md` §4.1–4.4, §5.1, §5.3, §7.3; GM3 roadmap row.
**External — `glaze-compositor`, `glaze-touch`, `glaze-protocols`,
`glaze-session`, Taoci; not implemented in this repository.** Raku stays
`glaze`-independent; portable logic is in `raku-core::nav` (tested),
referenced below.

GM3 in-repo (this repository, tested): `raku-core::nav::homebar::HomeBar`
(portable home-bar recogniser; synthetic tracks recognised 20/20 for
home, switcher, quick switch; cancel spring `(0.32, 1.0)`),
`nav::synth`, `nav::switcher::Switcher` (+ `CloseRequest`), `nav::AppNav`
(`quick_switch`, `close`), `nav::rotation::RotationController`,
`nav::edge` edge-back policy, `motion::ROTATE`/`PROJECT_R_FAST`.
Everything below is the compositor-side contract; **no claim without a
run on the VM** (`docs/external/bench.md`, `mobile-vm.md`).

## 1. Home-bar recogniser (`glaze-touch`, `glaze-compositor`)

Reference portable implementation: `raku-core::nav::homebar`. Production
recogniser is `glaze-touch::home_bar` (`docs/external/glaze-touch.md`),
moving inside the compositor; a touch starting inside the bottom band is
**consumed**, all other touches pass through untouched.

- Indicator pill **134x5 pt**, **8 pt** from bottom; gesture band **24 pt**
  (`EDGE_SWIPE_ZONE_PX`); home-indicator band 34 pt.
- Recognition identical to `raku-core::nav::homebar` (design §4.1):
  - **Home**: up, release `v_y < -800 pt/s`, or `dy > 0.25 H` and
    `v_y < 300 pt/s`;
  - **Switcher**: up, `dy > 0.12 H`, then `|v| < 150 pt/s` for `120 ms`
    (pause); paused release at `dy > 0.25 H` reads Switcher;
  - **Quick switch**: horizontal along bar, `|dx| > 40 pt` and
    `|dx| > 2|dy|` → previous/next app in MRU, cards slide 1:1 with
    finger; `+1` towards older (drag right);
  - **Cancel**: any other release → spring back `(0.32, 1.0)`.
- From home: up from bar on home → no-op (rubber 8 pt); up again from
  Shelf → page 1 (shell).
- Velocity = least-squares slope per axis over trailing **100 ms**,
  `>= 3` samples (§5.1); resampling/prediction per `frame-sched.md`
  §6.7 (`docs/external/glaze-touch.md`).
- **Finger 1:1 while down; only release sprung.** Gesture handoff
  `v₀ = finger velocity / travel distance` for springs (§5.1).
- **GM3 acceptance**: synthetic tracks `home-fast`, `home-drag`
  (home), `switcher`, `quick-switch-right`/`quick-switch-left`, `cancel`
  (names from `raku-core::nav::synth`; external `glaze-touch::synth`);
  **home, switcher, quick switch each recognised 20/20** on the
  compositor recogniser too; verified by `glaze-touch` unit tests +
  `bench` scenario `switcher-scrub` (`docs/external/bench.md`).

## 2. Gesture emission (`glaze_shell_v1`, `docs/external/glaze-shell-v1.md`)

- `gesture(kind, progress, velocity)`; `kind = home|switcher|back|
  shade|qs` on the wire (naming unchanged; Raku `raku-core::nav::Gesture`
  consumes). `progress`,`velocity` from the recogniser; release decision
  returned, not acted (§4.1).
- Per-frame anything over `glaze_shell_v1` on **one Wayland connection
  ordered with commits**; control socket tooling/tests only.
- Shell-driven springs via `animate_surface(surface, prop, target,
  response, damping)`; spring `page`/`cancel` `(0.32,1.0)`, `close`
  `(0.38,0.88)`, `rotate` `(0.45,1.0)`, projection `r = 0.99` switcher
  (§5.1/§5.3).

## 3. Switcher (`glaze-compositor mobile/switcher.rs`)

- **Drawn entirely by the compositor.** Model/geometry parity:
  `raku-core::nav::switcher`. Cards = window texture snapshots at **1/3
  resolution**, refreshed on entry and on background commit max **2 Hz**,
  radius `R_d` or **28**, cap 8 LRU (dropped on memory pressure, PSI),
  no shell-side reconstruction.
- Horizontal deck: card width **0.72 W**, overlap pitch **0.60 W**, depth
  scale `1 − 0.05·|i−focus|` for `i ≤ 2`, card top **150**, title row
  **44** (app icon 32 + Headline, CPU-painted once per title). Scrub
  projection `r = 0.99`.
- Swipe card up (`v_y < -600 pt/s` or `dy > 0.3 H`) → close
  (`raku-core::nav::card_closes`, `switcher::card_close`,
  `CARD_CLOSE_GRACE_MS = 5000`).
- **Switcher close sends `xdg_toplevel.close`.** The process gets **5 s**
  before the card disappears; **no SIGKILL from the shell**. Raku does
  not kill on close (`docs/external/gm2-launch.md`, `raku-core::apps`;
  app PID stable). `CloseRequest { method: XdgToplevelClose, kill:
  false, grace_ms: 5000 }`.
- **GM3 acceptance**: `gdbus`/synthetic close → `xdg_toplevel.close`
  emitted; card removed after 5 s; PID unchanged; `switcher-scrub`
  bench scenario p95 ≤ 16.6 ms; cards at 1/3 res (`docs/external/bench.md`).
- `glaze_shell_v1` switcher events for a GTK shell (if Raku renders
  cards itself) are versioned extensions; baseline compositor draws
  cards.

## 4. Rotation (`glaze-compositor`, `iio-sensor-proxy`, Taoci)

- Sensor `net.hadess.SensorProxy` → output transform (external). Portable
  model `raku-core::nav::rotation::RotationController`.
- Snap to **90°**; **debounce 400 ms** stable; `rotation_lock`; phone
  home stays portrait; apps follow unless `rotation_lock`; touch
  transformed with output.
- Sequence (§4.4): snapshot old frame → configure apps with new size
  (**ack timeout 250 ms**, convergence freeze) → animate snapshot
  rotating 90° with spring `rotate` **(0.45, 1.0)** while crossfading to
  first new frame at **p > 0.6**.
- **App PID unchanged; re-configure within 250 ms.** No respawn; only
  `xdg_toplevel` configure with new size.
- **GM3 acceptance**: rotation with `foot` keeps PID and re-configures
  within 250 ms; `rotate` bench scenario (10 rotations) p95 ≤ 16.6 ms;
  `docs/external/bench.md`. Not verifiable in this repository.
- `ext-idle-notify`/output transform + sensor external.

## 5. Edge-back policy (`glaze-compositor`, `glaze-touch`, Taoci)

- **Wayland has no back request.** Left-edge swipes go **to the app**
  (libadwaita `AdwNavigationView`, GTK own swipe-back). Left edge only;
  inward `dx > 40`, `dx.abs() > 1.5*dy.abs()`, 24 pt band. Right edge
  unused. **No global back intercept.**
- `raku-core::nav::classify` left-edge `Gesture::Back`;
  `nav::apply_edge_back`. Raku-native stacks pop via `AppNav::back`.
- Apps flagged `X-Glaze-EdgeBack=key` (Taoci override;
  `AppEntry::x_glaze["EdgeBack"] = "key"`, `nav::edge::edge_back_mode`)
  get a compositor swipe sending **`KEY_BACK`** via
  **`zwp_virtual_keyboard_v1`** (§4.3; same path as §4.6 space-bar
  arrows; no cursor-move in input-method-v2). Not flagged → swipe to
  app.
- `zwp_text_input_v3`/`zwp_input_method_v2`/`zwp_virtual_keyboard_v1`
  key injection external (`docs/external/glaze-shell-v1.md`, GM5).

## 6. In-repo reference (tested) vs external

| Piece | In-repo `raku-core` | External |
|---|---|---|
| Recognition thresholds + precedence | `nav::homebar` consts; tests | `glaze-touch` parity |
| Synthetic tracks 20/20 | `nav::synth`; tests | `glaze-touch::synth`, `bench` |
| `gesture` emission | model outputs | `glaze_shell_v1.gesture` |
| Switcher model + geometry + close | `nav::switcher`, `card_closes` | compositor draw, `xdg_toplevel.close` |
| Rotation model + numbers | `nav::rotation` | sensor, output transform, snapshot, 250 ms ack, PID |
| Edge-back policy | `nav::edge`, `apply_edge_back` | `zwp_virtual_keyboard_v1` KEY_BACK, Taoci override |

## GM3 VM acceptance (external; no claim without a run)

On the Taoci aarch64 mobile VM (`docs/external/mobile-vm.md`):
synthetic home/switcher/quick-switch 20/20; `xdg_toplevel.close`;
rotation `foot` PID-stable + 250 ms re-configure; `xdg`-pass-through
edge back; `X-Glaze-EdgeBack=key` `KEY_BACK`; `switcher-scrub` +
`rotate` p95 ≤ 16.6 ms, jank ≤ 5 %; evidence under `docs/screens/`.
