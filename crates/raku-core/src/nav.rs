//! App stack, switcher and back handling for built-in apps.
//!
//! Pure state machine: the view layer asks it what to show. Gestures follow
//! `docs/design.md` 4.1 (home bar) with the shell-side thresholds
//! available to a layer-shell client.

use crate::apps::AppId;

pub mod edge;
pub mod homebar;
pub mod rotation;
pub mod switcher;
pub mod synth;

pub use edge::{Edge, EdgeBackAction, EdgeBackMode, edge_back_action, edge_back_mode};
pub use homebar::{Context, HomeBar, HomeBarEvent, Release as HomeBarRelease};
pub use rotation::{Orientation, RotationController, RotationEvent};
pub use switcher::{CloseRequest, Switcher, SwitcherCard};

/// What the view must do after an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    /// Nothing changed.
    Nothing,
    /// Bring this app to the front.
    App(AppId),
    /// Show the home surface (no app window).
    Home,
    /// Show the card switcher.
    Switcher,
    /// Back at the root with nothing to close.
    Unhandled,
}

/// MRU list of open apps plus the foreground state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppNav {
    /// Most recent first.
    mru: Vec<AppId>,
    foreground: Option<AppId>,
    switcher: bool,
}

impl AppNav {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn foreground(&self) -> Option<AppId> {
        if self.switcher { None } else { self.foreground }
    }

    pub fn switcher_open(&self) -> bool {
        self.switcher
    }

    /// Open apps, most recent first.
    pub fn open_apps(&self) -> &[AppId] {
        &self.mru
    }

    /// Anything of ours on screen above home.
    pub fn is_active(&self) -> bool {
        self.switcher || self.foreground.is_some()
    }

    fn touch(&mut self, app: AppId) {
        self.mru.retain(|a| *a != app);
        self.mru.insert(0, app);
    }

    /// Open (or re-focus) `app`.
    pub fn open(&mut self, app: AppId) -> Show {
        self.touch(app);
        self.foreground = Some(app);
        self.switcher = false;
        Show::App(app)
    }

    /// Home: app stays open in the background (like a phone home button).
    pub fn home(&mut self) -> Show {
        if !self.is_active() {
            return Show::Nothing;
        }
        self.foreground = None;
        self.switcher = false;
        Show::Home
    }

    /// Back. `app_consumed` is true when the foreground app handled it itself
    /// (sub-page popped, search cleared).
    pub fn back(&mut self, app_consumed: bool) -> Show {
        if self.switcher {
            self.switcher = false;
            return match self.foreground {
                Some(a) => Show::App(a),
                None => Show::Home,
            };
        }
        if self.foreground.is_some() {
            if app_consumed {
                return Show::Nothing;
            }
            self.foreground = None;
            return Show::Home;
        }
        Show::Unhandled
    }

    /// Toggle the switcher. Needs at least one open app to be useful.
    pub fn switcher(&mut self) -> Show {
        if self.switcher {
            self.switcher = false;
            return match self.foreground {
                Some(a) => Show::App(a),
                None => Show::Home,
            };
        }
        if self.mru.is_empty() {
            return Show::Nothing;
        }
        self.switcher = true;
        Show::Switcher
    }

    /// Close one card. Closing the foreground app falls back to the
    /// switcher (or home when nothing is left).
    pub fn close(&mut self, app: AppId) -> Show {
        self.mru.retain(|a| *a != app);
        if self.foreground == Some(app) {
            self.foreground = None;
        }
        if self.mru.is_empty() {
            self.switcher = false;
            return Show::Home;
        }
        if self.switcher {
            Show::Switcher
        } else {
            match self.foreground {
                Some(a) => Show::App(a),
                None => Show::Home,
            }
        }
    }

    /// Quick switch along the home bar: `+1` = next older app, `-1` = newer.
    pub fn quick_switch(&mut self, dir: i32) -> Show {
        if self.mru.len() < 2 {
            return Show::Nothing;
        }
        let cur = self
            .foreground
            .and_then(|f| self.mru.iter().position(|a| *a == f))
            .unwrap_or(0);
        let n = self.mru.len() as i32;
        let next = (cur as i32 + dir).rem_euclid(n) as usize;
        let app = self.mru[next];
        // Keep MRU order stable while stepping: only focus, do not reorder.
        self.foreground = Some(app);
        self.switcher = false;
        Show::App(app)
    }
}

/// System gesture recognised from one finger release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Home,
    Switcher,
    Back,
    /// Along the home bar: `+1` towards older apps.
    QuickSwitch(i32),
}

/// One finger stroke, in screen points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub start: (f64, f64),
    pub end: (f64, f64),
    /// Speed over the last ~100 ms before release, pt/s.
    pub release_speed: f64,
    /// Vertical release velocity, pt/s (negative = up).
    pub release_vy: f64,
}

const EDGE: f64 = 24.0;
const MIN_TRAVEL: f64 = 40.0;

/// Classify a stroke on a `screen` of `(w, h)` (design doc 4.1 / 4.3):
///
/// - bottom edge, up, fast (`v_y < -800`) or `dy > 0.25 H` while moving: Home;
/// - bottom edge, up `> 0.12 H` and released nearly still (< 150 pt/s):
///   Switcher (the "pause");
/// - bottom edge, mostly horizontal `|dx| > 40`: quick switch;
/// - left edge, inward: Back.
pub fn classify(stroke: Stroke, screen: (f64, f64)) -> Option<Gesture> {
    let (w, h) = screen;
    let dx = stroke.end.0 - stroke.start.0;
    let dy = stroke.end.1 - stroke.start.1;
    let up = -dy;

    if stroke.start.1 >= h - EDGE {
        if dx.abs() > MIN_TRAVEL && dx.abs() > 2.0 * dy.abs() {
            // Dragging right shows the older app (cards slide with finger).
            return Some(Gesture::QuickSwitch(if dx > 0.0 { 1 } else { -1 }));
        }
        if up >= MIN_TRAVEL && up > dx.abs() {
            if stroke.release_vy < -800.0 || (up > 0.25 * h && stroke.release_speed >= 150.0) {
                return Some(Gesture::Home);
            }
            if up > 0.12 * h && stroke.release_speed < 150.0 {
                return Some(Gesture::Switcher);
            }
            if up > 0.12 * h {
                return Some(Gesture::Home);
            }
        }
        return None;
    }
    // §4.3 edge-back policy: **left-edge** swipes inward only. Swipes go
    // to the app; `X-Glaze-EdgeBack=key` apps get KEY_BACK via
    // `zwp_virtual_keyboard_v1`. No global back intercept. (`w` unused
    // for back now; kept for signature stability.)
    let _ = w;
    let from_left = stroke.start.0 <= EDGE;
    if from_left && dx >= MIN_TRAVEL && dx.abs() > 1.5 * dy.abs() {
        return Some(Gesture::Back);
    }
    None
}

/// Apply a recognised gesture. `app_consumed_back` as in [`AppNav::back`].
pub fn apply(nav: &mut AppNav, g: Gesture, app_consumed_back: bool) -> Show {
    match g {
        Gesture::Home => nav.home(),
        Gesture::Switcher => nav.switcher(),
        Gesture::Back => nav.back(app_consumed_back),
        Gesture::QuickSwitch(d) => nav.quick_switch(d),
    }
}

/// Edge-back-aware variant of [`apply`] (design §4.3).
///
/// [`Gesture::Back`] is left-edge only. What happens then depends on
/// `mode`:
/// - [`edge::EdgeBackMode::App`]: swipe goes to the app; shell does
///   nothing (no global back intercept) → [`Show::Nothing`];
/// - [`edge::EdgeBackMode::Key`]: compositor sends `KEY_BACK` via
///   `zwp_virtual_keyboard_v1`; shell-native stacks still pop via
///   [`AppNav::back`] when `app_consumed_back` is `false`.
///
/// `xdg_toplevel.close`-style shell back for Raku-native apps uses
/// [`apply`] directly. Returns `(Show, edge::EdgeBackAction)` so the
/// caller can emit key injection.
pub fn apply_edge_back(
    nav: &mut AppNav,
    g: Gesture,
    mode: edge::EdgeBackMode,
    app_consumed_back: bool,
) -> (Show, Option<edge::EdgeBackAction>) {
    match g {
        Gesture::Back => {
            let action = edge::edge_back_action(mode);
            match action {
                // swipe delivered to the app itself
                edge::EdgeBackAction::PassToApp => (Show::Nothing, Some(action)),
                // flagged app: compositor injects KEY_BACK; shell pops
                // native stack when the app didn't consume it
                edge::EdgeBackAction::SendKeyBack => (
                    if app_consumed_back {
                        Show::Nothing
                    } else {
                        nav.back(false)
                    },
                    Some(action),
                ),
            }
        }
        other => (apply(nav, other, app_consumed_back), None),
    }
}

/// A switcher card swiped up this fast/far closes the app (design 4.2).
pub fn card_closes(dy: f64, vy: f64, screen_h: f64) -> bool {
    vy < -600.0 || -dy > 0.3 * screen_h
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: (f64, f64) = (360.0, 640.0);

    fn up(dy: f64, v_speed: f64, vy: f64) -> Stroke {
        Stroke {
            start: (180.0, 636.0),
            end: (180.0, 636.0 - dy),
            release_speed: v_speed,
            release_vy: vy,
        }
    }

    #[test]
    fn open_home_back_flow() {
        let mut n = AppNav::new();
        assert_eq!(n.open(AppId::Notes), Show::App(AppId::Notes));
        assert_eq!(n.back(true), Show::Nothing);
        assert_eq!(n.back(false), Show::Home);
        assert_eq!(n.back(false), Show::Unhandled);
        assert_eq!(n.open_apps(), &[AppId::Notes]);
        assert_eq!(n.home(), Show::Nothing);
    }

    #[test]
    fn switcher_and_close() {
        let mut n = AppNav::new();
        assert_eq!(n.switcher(), Show::Nothing);
        n.open(AppId::Clock);
        n.open(AppId::Files);
        assert_eq!(n.open_apps(), &[AppId::Files, AppId::Clock]);
        assert_eq!(n.switcher(), Show::Switcher);
        assert_eq!(n.foreground(), None);
        assert_eq!(n.close(AppId::Files), Show::Switcher);
        assert_eq!(n.back(false), Show::Home);
        assert_eq!(n.close(AppId::Clock), Show::Home);
        assert!(!n.is_active());
    }

    #[test]
    fn quick_switch_cycles_without_reordering() {
        let mut n = AppNav::new();
        n.open(AppId::Clock);
        n.open(AppId::Files);
        n.open(AppId::Notes);
        assert_eq!(n.quick_switch(1), Show::App(AppId::Files));
        assert_eq!(n.quick_switch(1), Show::App(AppId::Clock));
        assert_eq!(n.quick_switch(1), Show::App(AppId::Notes));
        assert_eq!(n.quick_switch(-1), Show::App(AppId::Clock));
        assert_eq!(n.open_apps()[0], AppId::Notes);
    }

    #[test]
    fn gestures() {
        assert_eq!(classify(up(300.0, 1000.0, -1200.0), S), Some(Gesture::Home));
        assert_eq!(classify(up(100.0, 20.0, 0.0), S), Some(Gesture::Switcher));
        assert_eq!(classify(up(100.0, 400.0, -300.0), S), Some(Gesture::Home));
        assert_eq!(classify(up(20.0, 10.0, 0.0), S), None);
        let sw = Stroke {
            start: (100.0, 636.0),
            end: (200.0, 630.0),
            release_speed: 300.0,
            release_vy: 0.0,
        };
        assert_eq!(classify(sw, S), Some(Gesture::QuickSwitch(1)));
        let back = Stroke {
            start: (5.0, 300.0),
            end: (120.0, 310.0),
            release_speed: 300.0,
            release_vy: 0.0,
        };
        assert_eq!(classify(back, S), Some(Gesture::Back));
        let scroll = Stroke {
            start: (180.0, 300.0),
            end: (180.0, 100.0),
            release_speed: 900.0,
            release_vy: -900.0,
        };
        assert_eq!(classify(scroll, S), None);
    }

    #[test]
    fn edge_back_policy_apply() {
        use crate::nav::edge::{EdgeBackAction, EdgeBackMode};
        let mut n = AppNav::new();
        n.open(AppId::Notes);
        // default: swipe goes to app; no global back intercept
        let (show, action) = apply_edge_back(&mut n, Gesture::Back, EdgeBackMode::App, false);
        assert_eq!(show, Show::Nothing);
        assert_eq!(action, Some(EdgeBackAction::PassToApp));
        assert_eq!(n.foreground(), Some(AppId::Notes)); // untouched
        // X-Glaze-EdgeBack=key: KEY_BACK injected; shell pops when app didn't consume
        let (show, action) = apply_edge_back(&mut n, Gesture::Back, EdgeBackMode::Key, false);
        assert_eq!(show, Show::Home);
        assert_eq!(action, Some(EdgeBackAction::SendKeyBack));
        // other gestures unaffected
        n.open(AppId::Notes);
        let (show, action) = apply_edge_back(&mut n, Gesture::Home, EdgeBackMode::App, false);
        assert_eq!(action, None);
        assert_eq!(show, Show::Home);
    }

    #[test]
    fn card_close_rule() {
        assert!(card_closes(-50.0, -700.0, 640.0));
        assert!(card_closes(-250.0, -10.0, 640.0));
        assert!(!card_closes(-50.0, -100.0, 640.0));
    }
}
