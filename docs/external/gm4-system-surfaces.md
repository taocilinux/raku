# External spec: GM4 System surfaces

Source: `docs/design.md` §3.1–3.4, §4.3, §5.1, §5.2, §7.3; GM4 row;
§11.2. **External — `glaze-compositor`, `glaze-service`, `glaze-session`,
`glaze-protocols`, Taoci portal, PAM/fprintd, NetworkManager, BlueZ,
ModemManager, rfkill, MPRIS, logind, PipeWire, power-profiles-daemon,
`glaze-dock`, LED sysfs, `ext-image-copy-capture-v1`, `iio-sensor-proxy`;
not implemented in this repository.** Raku stays `glaze`-independent;
portable models are in `raku-core` (tested), referenced below.

GM4 in-repo (this repository, tested): `raku-core::lock`,
`raku-core::notify`, `raku-core::deck`, `raku-core::ember`,
`raku-core::haptics`, `nav::homebar` (swipe-up unlock), `motion`
(springs incl. shake/ember/sheet, `RUBBER_RELEASE`); clock. Everything
below is the external contract; **no claim without a run**
(`docs/external/bench.md`, `mobile-vm.md`).

## 1. Lock screen (`raku --lock`, `ext-session-lock-v1`, PAM)

- Client **`raku --lock`**; **`ext-session-lock-v1`** (served,
  `glaze-compositor handlers/session_lock.rs`); **one lock surface per
  output**; **never a fake fullscreen window**. Model `raku-core::lock`.
- **PAM `pam_unix`, optional `fprintd`** auth; **never fake**;
  `PinVerifier` injected in-repo; production verifies via PAM. Wrong PIN
  **rejected**; buffer cleared; stays locked.
- Layout §3.1/§11.2: date Headline **64 pt**; hero clock serif
  **88/88**; `label_on_wallpaper`; **up to 3 notification stacks**
  (y404 pitch96 gap12); **torch + camera 50 pt pills** bottom corners
  (long-press **250 ms** + `light` haptic, `raku-core::haptics::Light`).
- Unlock: swipe up from bottom (home-bar `nav::homebar`; `dy>0.25H`/vy
  rules); `progress` drives wallpaper blur-in + clock lift; **PIN pad on
  `glass.thick`, 4x3 keys 78 pt circles** (`glass` external GM6; paper
  fallback). Wrong PIN: horizontal **shake 3 cycles, 8 pt, spring
  (0.25,0.3)**; reduced motion → red text only.
- **Wake latency**: power → first lit frame **≤ 100 ms**; lock surface
  last buffer kept; DPMS on; no re-render. External compositor.
- `glass.thick`/paper external GM6.
- **GM4 acceptance**: **lock/unlock 20 cycles** (`LOCK_CYCLES=20`);
  **wrong PIN rejected** (in-repo model + test verifier; real PAM
  external); `ext-session-lock-v1`; one surface/output; no fake window;
  not runnable in this repository.

## 2. Notifications (`glaze-service`, `org.freedesktop.Notifications`, Focus1)

- **Server `glaze-service::notifications`** (freedesktop
  `org.freedesktop.Notifications`); shell renders banners + centre.
  **`notify-send` banner shows** (external server; model in-repo).
- Banner §3.2/§11.2: top **8 pt** inset; `glass.ultrathin`→`thin`;
  radius **22**; **4 s**, **8 s with actions**, **persistent
  `urgency=critical`**; swipe up dismiss; pull down expand actions +
  inline reply; **max 1 banner visible**; queue **coalesces per app**;
  card 358x80 x16 icon32 stack step **8**. `notify.rs`. Glass external
  GM6; paper fallback.
- Centre: swipe down from **top-left 60 %** of status bar (§4.3);
  `glass.regular`; **grouped by app** (stack **3** offset cards **8 pt**
  step); **"Clear" per group**; time sections **Today / Earlier**.
  `notify::Notifications::grouped`.
- **Focus modes** `Do not disturb`, `Sleep`, `Work`: per-app allow
  lists; schedule; published **`org.taoci.Glaze.Focus1`** so apps can
  query (`notify::Focus`, `FocusMode`). **External** service.
- `replaces_id`, `app_id`, `urgency`, `actions`, inline reply;
  `org.freedesktop.Notifications` semantics external.
- `glass` external GM6.

## 3. Quick deck (`glaze-service`, backends, `Focus1`, compositor socket)

- Swipe down **top-right 40 %** phone / top-right corner tablet (§4.3);
  `glass.regular`; **4-column**; module **72 pt**; gap **14**; margin
  30; first-row y70; 1x1 radius22 active `accent`; `sheet` spring;
  long-press **400 ms** expanded sheet; edited in Settings → Quick deck.
  `raku-core::deck`. Glass external GM6.
- Modules (§3.3): Connectivity 2x2 (Wi-Fi/BT/mobile/airplane), Media
  2x2 (MPRIS), Brightness 1x2 + Volume 1x2, Rotation-lock, Focus, Torch,
  Dock mode, Screen record, Low power 1x1.
- **Backends external**: NetworkManager D-Bus, BlueZ, ModemManager,
  rfkill; MPRIS; logind `Session.SetBrightness`; **PipeWire** (`wpctl` →
  native); compositor control socket; `org.taoci.Glaze.Focus1`; LED
  class sysfs; `glaze-dock` override (convergence §1); `ext-image-copy-
  capture-v1`; power-profiles-daemon.
- Sliders 1:1; haptic `selection` at **0/100 % + each 10 % detent**
  (volume; `raku-core::deck::Slider`, `haptics`; feedbackd external
  `docs/design.md` §5.2).
- **GM4 acceptance**: **Wi-Fi toggle changes `nmcli radio wifi`**
  (external NetworkManager backend; portable toggle + `Backend` trait
  in-repo); not runnable in this repository.

## 4. Ember + Live tasks (`org.taoci.Glaze.LiveTasks1`, `glaze-service`)

- Ember §3.4 model `raku-core::ember`. Pill centred under status bar or
  cutout (`cutout_rect`, O3); compact **126x36**, expanded **360x84**,
  full **360x180**; radius `h/2`→**40**; spring `ember` **(0.45,0.76)**;
  fill **`#141210`** both schemes + T0; tap→expand; long-press→full +
  actions; tap-outside→compact; **seconds digits only screen-on +
  visible** (§6.8).
- **D-Bus `org.taoci.Glaze.LiveTasks1`** served by `glaze-service`;
  rendered by shell; **external**. API:
  `Start(app_id s, template s, fields a{sv}) → id s`;
  `Update(id, fields)` **1 Hz per task**; `End(id, linger_s)`.
  Templates `timer` (monotonic `deadline_ms`, **shell counts down
  itself**, **0 app wakeups**), `progress` (`0..1`+label), `media`
  (auto MPRIS, no app call; external), `call`, `navigation` (maneuver +
  distance), `record` (mic/camera/screen in use; **always shown,
  privacy, not dismissible**). **Max 2 visible** compact split
  left/right; rest lock-screen list.
- `gdbus call ... LiveTasks1.Start ... timer` counts down; **0 app
  wakeups** (§6.8 screen-off; kernel timers in `glaze-service`
  external).
- **GM4 acceptance**: **`gdbus call ... LiveTasks1.Start` timer counts
  down with 0 app wakeups** (external `glaze-service` + §6.8; portable
  model in-repo); not runnable in this repository.

## 5. Haptics (`feedbackd`, Taoci theme)

- `raku-core::haptics::Haptic` → **feedbackd D-Bus
  `org.sigxcpu.Feedback.TriggerFeedback`**, Taoci `taoci.json`;
  `Light`(torch/camera, edit), `Medium`(edit enter), `Snap`, `Selection`
  (sliders/page), …; **fired on threshold crossings, never per frame**;
  non-blocking channel → D-Bus worker; **≤ 10 ms**; **off silent mode /
  Settings**. Event names **(verify)**. External (`docs/design.md`
  §5.2). Long-press torch/camera `light`; PIN...

## GM4 VM acceptance (external; no claim without a run)

Taoci aarch64 mobile VM (`mobile-vm.md`): **lock/unlock 20 cycles**;
**wrong PIN rejected**; **`notify-send` banner shows**; **Wi-Fi toggle
changes `nmcli radio wifi`**; **`gdbus call ... LiveTasks1.Start` timer
counts down, 0 app wakeups**; `ext-session-lock-v1`, PAM/fprintd;
notification server; backends; evidence under `docs/screens/`. Not
verifiable in this repository.
