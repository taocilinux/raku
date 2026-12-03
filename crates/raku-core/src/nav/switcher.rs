//! App switcher model (design §4.2).
//!
//! Cards are MRU-ordered. Geometry (reference 390x844 phone, §11.2):
//! card width `0.72 W`, pitch `0.60 W`, card top `150`, radius `R_d`
//! (display corner, VM 0) or `28`, depth scale `1 − 0.05·|i−focus|` for
//! `i ≤ 2`, title row `44` above the card (app icon 32 + Headline).
//! Swipe a card up (`v_y < −600 pt/s` or `dy > 0.3 H`) → close
//! (`xdg_toplevel.close`, then the process gets **5 s** before the card
//! disappears, **no SIGKILL from the shell**).
//!
//! The cards are *drawn entirely by the compositor*
//! (`glaze-compositor mobile/switcher.rs`, external); this is the
//! portable model + geometry. Close emits a [`CloseRequest`]; sending
//! `xdg_toplevel.close` is external (`docs/external/gm3-navigation.md`).
//!
//! Scrub uses projection `r = 0.99` (fast, [`motion::PROJECT_R_FAST`])
//! for the horizontal deck (§5.3).

use crate::motion;

/// Card width ratio of output width (§4.2, §11.2).
pub const CARD_WIDTH_RATIO: f64 = 0.72;
/// Overlap pitch ratio of output width (§4.2, §11.2).
pub const CARD_PITCH_RATIO: f64 = 0.60;
/// Card top, pt (§11.2).
pub const CARD_TOP_PX: f64 = 150.0;
/// Title row height above card: icon 32 + Headline (§4.2, §11.2).
pub const TITLE_ROW_PX: f64 = 44.0;
/// Title icon size, pt (§4.2).
pub const TITLE_ICON_PX: f64 = 32.0;
/// Card corner radius fallback when no `R_d`, pt (§4.2).
pub const CARD_RADIUS_PX: f64 = 28.0;
/// Depth scale per index `1 − 0.05·|i−focus|`, applied `i ≤ 2` (§4.2).
pub const DEPTH_SCALE_STEP: f64 = 0.05;
/// Depth scale applies only to cards within this index distance.
pub const DEPTH_SCALE_MAX_INDEX: usize = 2;
/// Swipe-up close speed, pt/s (§4.2).
pub const CARD_CLOSE_VY_PT_S: f64 = -600.0;
/// Swipe-up close travel fraction of output height (§4.2).
pub const CARD_CLOSE_DY_FRAC: f64 = 0.3;
/// After `xdg_toplevel.close`, process gets this long before the card
/// disappears; never `SIGKILL` from the shell (§4.2).
pub const CARD_CLOSE_GRACE_MS: u64 = 5000;
/// Switcher scrub projection `r = 0.99` (§5.3).
pub const SCRUB_PROJECT_R: f64 = motion::PROJECT_R_FAST;

/// One app in the switcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitcherCard {
    /// App id (`app_id`, e.g. `org.taoci.foot`); keyed by string so
    /// external apps and Raku built-ins coexist.
    pub app_id: String,
    /// Window title (CPU-painted once per title, §4.2).
    pub title: String,
}

/// Portable `(x, y, w, h)` rect in pt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Request to close a card. `xdg_toplevel.close`; no `SIGKILL`; card
/// disappears after [`CARD_CLOSE_GRACE_MS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseRequest {
    pub app_id: String,
    /// `xdg_toplevel.close`.
    pub method: CloseMethod,
    pub grace_ms: u64,
    /// Never `SIGKILL` from the shell.
    pub kill: bool,
}

/// How the app is asked to close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseMethod {
    XdgToplevelClose,
}

/// Card depth scale `1 − 0.05·|i−focus|` for `|i−focus| ≤ 2`, else `0.9`.
pub fn depth_scale(index: usize, focus: usize) -> f64 {
    let d = index.abs_diff(focus);
    1.0 - DEPTH_SCALE_STEP * d.min(DEPTH_SCALE_MAX_INDEX) as f64
}

/// Card width `0.72 W`.
pub fn card_width(screen_w: f64) -> f64 {
    CARD_WIDTH_RATIO * screen_w
}

/// Pitch `0.60 W`.
pub fn card_pitch(screen_w: f64) -> f64 {
    CARD_PITCH_RATIO * screen_w
}

/// Unscaled card rect (before [`depth_scale`]). `radius_d` from device
/// TOML `panel_corner_radius_pt`, else [`CARD_RADIUS_PX`].
pub fn card_rect(
    index: usize,
    focus: usize,
    screen_w: f64,
    screen_h: f64,
    radius_d: Option<f64>,
) -> Rect {
    let _ = radius_d; // radius applied by renderer; geometry here is unscaled
    let w = card_width(screen_w);
    // aspect preserved: card height from output aspect (§11.2 281x608)
    let h = w * (screen_h / screen_w.max(1.0));
    let pitch = card_pitch(screen_w);
    let centre_x = screen_w / 2.0 + (index as f64 - focus as f64) * pitch;
    Rect {
        x: centre_x - w / 2.0,
        y: CARD_TOP_PX + TITLE_ROW_PX,
        w,
        h,
    }
}

/// Card corner radius: `R_d` or [`CARD_RADIUS_PX`].
pub fn card_radius(radius_d: Option<f64>) -> f64 {
    radius_d.unwrap_or(CARD_RADIUS_PX)
}

/// Swipe-up close test (`v_y < −600` or `dy > 0.3 H`, §4.2). `dy` is
/// **upward** travel, pt (positive up); `vy` pt/s (negative up).
pub fn card_close(dy: f64, vy: f64, screen_h: f64) -> bool {
    vy < CARD_CLOSE_VY_PT_S || dy > CARD_CLOSE_DY_FRAC * screen_h
}

/// Switcher ordered MRU + focus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Switcher {
    /// Most recent first.
    cards: Vec<SwitcherCard>,
    focus: usize,
}

impl Switcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build from MRU `(app_id, title)`, most recent first.
    pub fn from_mru(cards: Vec<SwitcherCard>) -> Self {
        Self { cards, focus: 0 }
    }

    pub fn cards(&self) -> &[SwitcherCard] {
        &self.cards
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    pub fn focus(&self) -> usize {
        self.focus
    }

    pub fn focused(&self) -> Option<&SwitcherCard> {
        self.cards.get(self.focus)
    }

    /// Move focus along the deck (scrub/quick switch; MRU order kept).
    pub fn focus_by(&mut self, dir: i32) {
        if self.cards.is_empty() {
            return;
        }
        let n = self.cards.len() as i32;
        self.focus = (self.focus as i32 + dir).rem_euclid(n) as usize;
    }

    pub fn set_focus(&mut self, index: usize) {
        if index < self.cards.len() {
            self.focus = index;
        }
    }

    /// Swipe-up close for a card: returns the [`CloseRequest`] and
    /// removes the card. App is asked to close; it disappears after
    /// [`CARD_CLOSE_GRACE_MS`]; no `SIGKILL`. `None` if not present.
    pub fn close_card(&mut self, app_id: &str) -> Option<CloseRequest> {
        let pos = self.cards.iter().position(|c| c.app_id == app_id)?;
        self.cards.remove(pos);
        if self.focus >= self.cards.len() && self.focus > 0 {
            self.focus = self.cards.len() - 1;
        }
        Some(CloseRequest {
            app_id: app_id.to_string(),
            method: CloseMethod::XdgToplevelClose,
            grace_ms: CARD_CLOSE_GRACE_MS,
            kill: false,
        })
    }

    /// Card swiped up? `dy` upward travel (positive up), `vy` pt/s.
    pub fn swiped_up_close(dy: f64, vy: f64, screen_h: f64) -> bool {
        card_close(dy, vy, screen_h)
    }
}

#[cfg(test)]
mod tests {
    use super::super::card_closes;
    use super::*;

    fn card(id: &str) -> SwitcherCard {
        SwitcherCard {
            app_id: id.into(),
            title: id.into(),
        }
    }

    #[test]
    fn geometry_matches_design() {
        let w = 390.0;
        let h = 844.0;
        assert!((card_width(w) - 280.8).abs() < 1e-9); // 0.72*390
        assert!((card_pitch(w) - 234.0).abs() < 1e-9); // 0.60*390
        assert_eq!(CARD_TOP_PX, 150.0);
        assert_eq!(TITLE_ROW_PX, 44.0);
        assert_eq!(TITLE_ICON_PX, 32.0);
        assert_eq!(CARD_RADIUS_PX, 28.0);
        assert_eq!(card_radius(None), 28.0);
        assert_eq!(card_radius(Some(16.0)), 16.0); // R_d
        let r = card_rect(0, 0, w, h, None);
        assert!((r.w - 280.8).abs() < 1e-9);
        assert!((r.x - (w / 2.0 - 280.8 / 2.0)).abs() < 1e-9);
        assert!((r.y - (CARD_TOP_PX + TITLE_ROW_PX)).abs() < 1e-9);
        // pitch spacing between adjacent cards
        let r1 = card_rect(1, 0, w, h, None);
        assert!((r1.x - r.x - 234.0).abs() < 1e-9);
    }

    #[test]
    fn depth_scale_rule() {
        assert!((depth_scale(0, 0) - 1.0).abs() < 1e-12);
        assert!((depth_scale(1, 0) - 0.95).abs() < 1e-12);
        assert!((depth_scale(2, 0) - 0.90).abs() < 1e-12);
        assert!((depth_scale(3, 0) - 0.90).abs() < 1e-12); // i>2 → 0.9
        assert!((depth_scale(0, 1) - 0.95).abs() < 1e-12); // symmetric
        assert_eq!(DEPTH_SCALE_STEP, 0.05);
        assert_eq!(DEPTH_SCALE_MAX_INDEX, 2);
    }

    #[test]
    fn close_rule_and_grace() {
        assert!(card_close(50.0, -700.0, 844.0)); // vy < -600
        assert!(card_close(0.4 * 844.0, 0.0, 844.0)); // dy > 0.3H
        assert!(!card_close(50.0, -100.0, 844.0));
        assert_eq!(CARD_CLOSE_VY_PT_S, -600.0);
        assert_eq!(CARD_CLOSE_DY_FRAC, 0.3);
        assert_eq!(CARD_CLOSE_GRACE_MS, 5000);
        // raw GM0 `card_closes` convention (dy<0 up)
        assert!(card_closes(-50.0, -700.0, 844.0));
    }

    #[test]
    fn swipe_up_close() {
        let mut s = Switcher::from_mru(vec![card("a"), card("b"), card("c")]);
        assert!(Switcher::swiped_up_close(50.0, -700.0, 844.0));
        let req = s.close_card("b").unwrap();
        assert_eq!(req.app_id, "b");
        assert_eq!(req.method, CloseMethod::XdgToplevelClose);
        assert_eq!(req.grace_ms, CARD_CLOSE_GRACE_MS);
        assert!(!req.kill); // no SIGKILL
        assert_eq!(s.len(), 2);
        assert!(s.cards().iter().all(|c| c.app_id != "b"));
        assert!(s.close_card("nope").is_none());
    }

    #[test]
    fn mru_focus() {
        let mut s = Switcher::from_mru(vec![card("a"), card("b"), card("c")]);
        assert_eq!(s.focused().unwrap().app_id, "a");
        s.focus_by(1);
        assert_eq!(s.focused().unwrap().app_id, "b");
        s.focus_by(-1);
        assert_eq!(s.focused().unwrap().app_id, "a");
        s.focus_by(-1);
        assert_eq!(s.focused().unwrap().app_id, "c"); // wraps
        // focus follows list on close
        s.set_focus(2);
        s.close_card("c");
        assert_eq!(s.focus(), 1);
    }

    #[test]
    fn projection_fast() {
        assert_eq!(SCRUB_PROJECT_R, motion::PROJECT_R_FAST);
        assert_eq!(SCRUB_PROJECT_R, 0.99);
    }
}
