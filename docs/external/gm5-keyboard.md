# External spec: GM5 Keyboard (`glaze-keys`)

Source: `docs/design.md` §4.6, §5.1 `kbd`, §6.10, §7.1, §7.3, §11.4;
G1/G5; convergence D7. **External — `glaze` `apps/glaze-keys` +
`glaze-keys-core`, `glaze-compositor` input-method serving, `glaze-predict`,
`glaze-touch`, `zwp_*`, feedbackd; not implemented in this repository.**
Raku stays `glaze`-independent; portable keyboard core reference is
`raku-core::kbd` (tested); `kbd-type` bench + `KBD_KEY_TO_PREEDIT_BUDGET_MS`
GM1 check ready (producer external).

GM5 in-repo (this repository, tested): `raku-core::kbd` geometry +
normative §11.4, `Layout` (`us`/numeric/phone/email/url), `ContentPurpose`
+ `sensitive_data` gating, hit model ≤30 %, `NgramModel` unigram/bigram
+user n-grams + `predictive_row` 3-slot middle-best + `autocorrect` +
one-backspace `Autocorrect::revert`, `CursorMode` 12/24 pt + `ArrowKey`,
`Balloon`, `motion::KBD`, `bench::kbd_preedit_within_budget`. Everything
below is external; **no claim without a run** (`docs/external/bench.md`,
`mobile-vm.md`).

## 1. `apps/glaze-keys` (`glaze`, GTK4 layer-shell OSK)

- Own keyboard **`glaze-keys`** (G1/G5; §4.6; §7.1 `apps/glaze-keys`
  new in `glaze`; `glaze-keys-core` new portable; `wayland-client`,
  `wayland-protocols-misc`); **squeekboard fallback + TilesDE keyboard**
  (convergence D7). Supervised by `glaze-session` (`docs/external/
  glaze-session-handheld.md`). **External.**
- **layer-shell bottom**, exclusive zone; apps get configure with reduced
  area at same spring `kbd` `(0.38,1.0)` so field never jumps twice
  (§4.6); keyboard sheet `glass.thick`, paper fallback (GM6);
  **hidden when a physical keyboard is present** (convergence §4).
- Show/hide with app text-input activation.

## 2. Input-method protocols (`glaze-compositor`, GM5; §7.3)

- **`zwp_text_input_v3`** (apps); **`zwp_input_method_v2`** (+ popup
  surface) keyboard; **`zwp_virtual_keyboard_v1`** (key injection incl.
  **arrow keys for cursor mode** + `KEY_BACK` GM3; input-method-v2
  cannot move cursor). Smithay 0.7 states exist; **to add**.
  `raku-core::kbd` emits `Preedit`/`ArrowKey`; protocol external.
- **preedit**: `set_preedit_string`; **`surrounding_text`**; commit;
  autocorrect on space/punctuation; one backspace reverts (`Autocorrect`).
- **Disabled prediction** when `content_purpose` `password`/`PIN` or
  `content_hint` `sensitive_data` (§4.6; `ContentPurpose::prediction_
  disabled`, `prediction_allowed`).
- **key→preedit ≤ 30 ms** (`KBD_PREEDIT_BUDGET_MS`;
  `bench::KBD_KEY_TO_PREEDIT_BUDGET_MS=30`; `kbd-type` 100 keys +
  balloon scenario; `bench::kbd_preedit_within_budget`; **GM1 producer
  check ready; producer external**).

## 3. Geometry (§4.6 + §11.4 normative; `raku-core::kbd`)

Phone portrait reference 390 (scales with width); total keys area
**244 pt**: predictive row **44**; gap **10**; 4 key rows **pitch 46**
(key 36, gap 10); **16 bottom**; home-bar band **34**; sheet **278**;
landscape keys area **172**. Key width `(W−2·4−9·6)/10 ≈32.8`; gap **6**;
edge **4**; radius **8**; row2 centred; shift/backspace **52.2**; `123`
**52.2**; emoji **40**; return **80**; `kbd`. Paper-tinted keys +
level-1 hard offset; `glass.thick`. (Values in `raku-core::kbd`.)
**Balloon** 1.4x key width, **56** tall, **4** above, 32/36 600, hide
**80 ms** after up, edge shift inward, on touch-down. **Long-press
350 ms** accent strip (CLDR exemplar; slide to pick). `feedbackd
keyboard-key-pressed` on touch-down; silent off. (`raku-core::haptics`.)

## 4. Space-bar cursor mode (§4.6)

- Space long-press **300 ms**: keys fade **0.2 α**; **1 char per 12 pt
  horiz**; **1 line per 24 pt vert**; sent as **arrow keys** via
  `zwp_virtual_keyboard_v1` (not input-method-v2). `CursorMode`.
  `CURSOR_MODE_ALPHA`, `CURSOR_CHAR_PX=12`, `CURSOR_LINE_PX=24`.
- **GM5 acceptance**: space-bar cursor moves 5 chars (in-repo
  `CursorMode`; protocol external).

## 5. Predictive row + language model (`glaze-predict`, external)

- **3 slots; middle = best** (§4.6; `PREDICTIVE_ROW_SLOTS=3`);
  **prediction offers word after 3 letters** (`PREDICT_MIN_PREFIX=3`);
  `surrounding_text`; `set_preedit_string`; autocorrect on
  space/punctuation; **one backspace reverts**; disabled
  password/PIN/sensitive. In-repo `NgramModel` reference.
- **`glaze-predict`** (external): **Hunspell** dictionaries (Debian
  `hunspell-*`) + unigram/bigram counts; **user n-grams
  `~/.local/share/glaze/keys/` local only, clearable in Settings**;
  `glaze-keys-core`. `memfd`-mmap ≤40 MB (`raku`/`glaze-keys` budget
  §6.9).
- **GM5 acceptance**: prediction offers word after 3 letters
  (in-repo model; `glaze-predict` producer external).

## 6. Layouts, emoji, hit model

- **Layouts** from **XKB names** (`us`, `es`, `de`, …) + numeric, phone,
  email (`@`,`.`), URL (`/`,`.com`) keyed by `content_purpose` (§4.6).
  In-repo `Layout`; XKB external. `LayoutKind`.
- **Hit model**: dynamic target resizing; key hit areas grow **up to
  30 %** toward keys with high next-char probability (LM); visual fixed
  (`HIT_GROWTH_MAX=0.30`; `hit_test_adjusted`). 
- **Emoji**: panel **7x4 40pt** paged; categories; recents; search CLDR
  annotations; `fonts-noto-color-emoji`; skin-tone long-press (§4.6).
  `LayoutKind::Emoji`. CLDR/font external.
- **Typing "hello world" in a GTK4 entry via synthetic taps** (GM5
  external; `glaze-touch::synth`, `kbd-type` bench).

## 7. GM5 VM acceptance (external; no claim without a run)

Taoci aarch64 mobile VM + `glaze-compositor` + `apps/glaze-keys`:
type "hello world" in a GTK4 entry via synthetic taps; prediction
offers word after 3 letters; space-bar cursor moves 5 chars; password
field no predictions; **kbd-type key→preedit p95 ≤ 30 ms**; `kbd-type`
scenario p95 ≤16.6 ms jank ≤5 %; `docs/external/bench.md`,
`mobile-vm.md`. Not verifiable in this repository.
