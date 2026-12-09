//! `raku-core` - GTK-free logic of Raku, the phone and tablet shell.
//!
//! Phase GM0 of `docs/design.md` (build order: daily-use first, then iOS
//! polish): the portable core. Every module is deterministic (callers inject
//! time, paths and command output) so it is unit-tested on any host; a view
//! layer only binds it to widgets. `raku-core` has no UI dependencies and no
//! dependency on any other Glaze crate: Raku stands alone with own tokens.
//!
//! - [`apps`]     - built-in app catalogue, icon plates (design tokens), launchers.
//! - [`theme`]    - own Glaze Glass tokens (`Color`, `Palette`, `ThemeRole`, WCAG contrast).
//! - [`motion`]   - springs, rubber band, projection.
//! - [`dynamic`]  - dynamic colour from wallpaper (OKLab k-means).
//! - [`layout`]   - home grid, pages, folders, widget placement, reflow, `mobile-home.toml`.
//! - [`shelf`]    - Shelf app library: categories + frecency.
//! - [`edit`]     - edit-mode (jiggle) state machine.
//! - [`ember`]    - Ember (island) + Live tasks (GM4).
//! - [`haptics`]  - haptic event enum.
//! - [`material`] - Glaze Glass materials, GPU tiers, vibrancy (GM6).
//! - [`kbd`]      - on-screen keyboard portable core, `glaze-keys` (GM5).
//! - [`lock`]     - lock screen model (GM4; ext-session-lock + PAM external).
//! - [`nav`]      - app stack / switcher / back state machine and gestures.
//! - [`notify`]   - notifications model + focus modes (GM4).
//! - [`calc`]     - calculator keypad state machine.
//! - [`deck`]     - Quick deck (control centre) model (GM4).
//! - [`clock`]    - stopwatch, timer, alarms, world clocks, civil time.
//! - [`desktop`]  - freedesktop desktop-entry parsing + application registry + `Exec` expansion.
//! - [`store`]    - atomic JSON persistence helpers, XDG paths.

pub mod apps;
pub mod bench;
pub mod calc;
pub mod clock;
pub mod deck;
pub mod desktop;
pub mod dynamic;
pub mod edit;
pub mod ember;
pub mod haptics;
pub mod icons;
pub mod kbd;
pub mod layout;
pub mod lock;
pub mod material;
pub mod motion;
pub mod nav;
pub mod notify;
pub mod power;
pub mod sched;
pub mod search;
pub mod shelf;
pub mod store;
pub mod tablet;
pub mod theme;
pub mod widget;
