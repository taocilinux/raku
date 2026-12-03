//! Tablet multitasking (design §4.5, GM8).
//!
//! `glaze-compositor policy/tablet.rs`, **`TabletPolicy`** short side
//! **≥600 pt**; split/slide-over/floating; `glaze-wm` tiling; **external**
//! (`docs/external/gm8-tablet.md`). This is the portable model + geometry;
//! `raku-core::layout` emits tablet grids (GM0); PIDs stable (no respawn;
//! GM3); `profile(name)` `handheld|tablet|desktop|docked` (GM1); dock
//! event `profile=desktop` → pad page (§7.2) external.
//!
//! **GM8 acceptance**: VM tablet 1280x800 landscape; two `foot` split
//! 67/33 via divider drag; slide-over stash/restore; **all PIDs stable**
//! (external compositor; portable model + geometry tested).

use crate::motion::{self, SpringParams};

/// Short side ≥ this → tablet (§4.5).
pub const TABLET_MIN_SHORT_SIDE_PX: f64 = 600.0;
/// Split divider width, pt.
pub const DIVIDER_PX: f64 = 10.0;
/// Divider grip, pt.
pub const GRIP_W_PX: f64 = 4.0;
pub const GRIP_H_PX: f64 = 36.0;
/// Split spring `(0.3, 1.0)` (§4.5).
pub const SPLIT_SPRING: SpringParams = SpringParams::new(0.3, 1.0);
/// Dragging past this closes that side (§4.5).
pub const CLOSE_SIDE_FRAC: f64 = 0.15;
/// Slide-over width, pt (§4.5).
pub const SLIDE_OVER_WIDTH_PX: f64 = 375.0;
/// Slide-over inset, pt.
pub const SLIDE_OVER_INSET_PX: f64 = 12.0;
/// Stash tab remaining, pt.
pub const SLIDE_OVER_STASH_TAB_PX: f64 = 4.0;
/// Floating max windows (§4.5).
pub const FLOATING_MAX: usize = 4;
/// Floating corner resize handle, pt.
pub const RESIZE_HANDLE_PX: f64 = 32.0;
/// Floating min size, pt.
pub const FLOATING_MIN_W_PX: f64 = 320.0;
pub const FLOATING_MIN_H_PX: f64 = 320.0;
/// `glass.regular` stage. GM6 external.
/// Entry split zones (§4.5): left/right 25 %, centre float, edge col slide-over.
pub const ENTRY_SIDE_FRAC: f64 = 0.25;
/// Split ratio (§4.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitRatio {
    /// 50/50.
    #[default]
    Half,
    /// 33/67.
    Third67,
    /// 67/33.
    TwoThirds33,
}

impl SplitRatio {
    /// `(a, b)` fractions summing 1. Landscape `33/67`,`67/33`,`50/50`;
    /// portrait `50/50`.
    pub const fn fractions(self) -> (f64, f64) {
        match self {
            SplitRatio::Half => (0.5, 0.5),
            SplitRatio::Third67 => (1.0 / 3.0, 2.0 / 3.0),
            SplitRatio::TwoThirds33 => (2.0 / 3.0, 1.0 / 3.0),
        }
    }

    /// Snap a divider drag `pos` `0..1` to nearest ratio; `None` if
    /// dragged past `CLOSE_SIDE_FRAC` (close that side).
    pub fn snap(pos: f64, landscape: bool) -> SplitSnap {
        if pos < CLOSE_SIDE_FRAC {
            return SplitSnap::CloseLeft;
        }
        if pos > 1.0 - CLOSE_SIDE_FRAC {
            return SplitSnap::CloseRight;
        }
        let candidates: &[SplitRatio] = if landscape {
            &[
                SplitRatio::Half,
                SplitRatio::Third67,
                SplitRatio::TwoThirds33,
            ]
        } else {
            &[SplitRatio::Half] // portrait 50/50
        };
        let mut best = SplitRatio::Half;
        let mut best_d = f64::INFINITY;
        for &c in candidates {
            let d = (c.fractions().0 - pos).abs();
            if d < best_d {
                best_d = d;
                best = c;
            }
        }
        SplitSnap::Ratio(best)
    }
}

/// Result of divider snap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitSnap {
    Ratio(SplitRatio),
    CloseLeft,
    CloseRight,
}

pub type Rect = (f64, f64, f64, f64);

/// Two-app split.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    pub ratio: SplitRatio,
    pub landscape: bool,
}

impl Split {
    /// Pixel rects `(a_rect, b_rect, divider_rect)`. `area` `(x,y,w,h)`.
    pub fn rects(&self, area: Rect) -> (Rect, Rect, Rect) {
        let (x, y, w, h) = area;
        let (fa, _fb) = self.ratio.fractions();
        let d = DIVIDER_PX;
        if self.landscape {
            let aw = ((w - d) * fa).round();
            let bw = w - d - aw;
            ((x, y, aw, h), (x + aw + d, y, bw, h), (x + aw, y, d, h))
        } else {
            let ah = ((h - d) * fa).round();
            let bh = h - d - ah;
            ((x, y, w, ah), (x, y + ah + d, w, bh), (x, y + ah, w, d))
        }
    }
}

/// Slide-over floating column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlideOverSide {
    #[default]
    Left,
    Right,
}

/// Slide-over state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SlideOver {
    pub side: SlideOverSide,
    /// stashed off-edge with `STASH_TAB_PX` remaining.
    pub stashed: bool,
}

impl SlideOver {
    /// rect for column in `area`; stashed → tab only.
    pub fn rect(&self, area: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
        let (x, y, w, h) = area;
        let i = SLIDE_OVER_INSET_PX;
        let col = SLIDE_OVER_WIDTH_PX;
        let base_x = match self.side {
            SlideOverSide::Left => x + i,
            SlideOverSide::Right => x + w - i - col,
        };
        if self.stashed {
            let tx = match self.side {
                SlideOverSide::Left => x,
                SlideOverSide::Right => x + w - SLIDE_OVER_STASH_TAB_PX,
            };
            (tx, y + i, SLIDE_OVER_STASH_TAB_PX, h - 2.0 * i)
        } else {
            (base_x, y + i, col, h - 2.0 * i)
        }
    }

    pub fn stash(&mut self) {
        self.stashed = true;
    }
    pub fn restore(&mut self) {
        self.stashed = false;
    }
}

/// Floating window stage (≤4).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FloatingStage {
    pub windows: Vec<FloatingWindow>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatingWindow {
    pub rect: (f64, f64, f64, f64),
    pub z: u32,
}

impl FloatingStage {
    /// Add floating; `false` if at `FLOATING_MAX`. Clamps min size.
    pub fn add(&mut self, mut rect: (f64, f64, f64, f64)) -> bool {
        if self.windows.len() >= FLOATING_MAX {
            return false;
        }
        rect.2 = rect.2.max(FLOATING_MIN_W_PX);
        rect.3 = rect.3.max(FLOATING_MIN_H_PX);
        let z = self.windows.iter().map(|w| w.z).max().unwrap_or(0) + 1;
        self.windows.push(FloatingWindow { rect, z });
        true
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }
}

/// Dock-drag entry zone (§4.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryZone {
    /// left 25 % → split left.
    SplitLeft,
    /// right 25 % → split right.
    SplitRight,
    /// centre → float.
    Float,
    /// edge column → slide-over.
    SlideOver,
}

/// Classify drop point `x` `0..1` in app area.
pub fn entry_zone(x_frac: f64) -> EntryZone {
    if x_frac <= ENTRY_SIDE_FRAC {
        EntryZone::SplitLeft
    } else if x_frac >= 1.0 - ENTRY_SIDE_FRAC {
        EntryZone::SplitRight
    } else {
        EntryZone::Float
    }
}

/// `TabletPolicy` short side ≥600.
pub fn is_tablet(short_side_pt: f64) -> bool {
    short_side_pt >= TABLET_MIN_SHORT_SIDE_PX
}

/// `motion::ROTATE` reuse; split spring.
pub const _ROTATE: SpringParams = motion::ROTATE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_design() {
        assert_eq!(TABLET_MIN_SHORT_SIDE_PX, 600.0);
        assert_eq!(DIVIDER_PX, 10.0);
        assert_eq!((GRIP_W_PX, GRIP_H_PX), (4.0, 36.0));
        assert_eq!(SPLIT_SPRING, SpringParams::new(0.3, 1.0));
        assert_eq!(CLOSE_SIDE_FRAC, 0.15);
        assert_eq!(SLIDE_OVER_WIDTH_PX, 375.0);
        assert_eq!(SLIDE_OVER_INSET_PX, 12.0);
        assert_eq!(SLIDE_OVER_STASH_TAB_PX, 4.0);
        assert_eq!(FLOATING_MAX, 4);
        assert_eq!(RESIZE_HANDLE_PX, 32.0);
        assert_eq!((FLOATING_MIN_W_PX, FLOATING_MIN_H_PX), (320.0, 320.0));
        assert_eq!(ENTRY_SIDE_FRAC, 0.25);
    }

    #[test]
    fn tablet_short_side_600() {
        assert!(!is_tablet(599.0));
        assert!(is_tablet(600.0)); // 1280x800 → 800
        assert!(is_tablet(800.0));
    }

    #[test]
    fn split_ratios_67_33_50() {
        assert_eq!(SplitRatio::Half.fractions(), (0.5, 0.5));
        assert_eq!(SplitRatio::Third67.fractions(), (1.0 / 3.0, 2.0 / 3.0));
        assert_eq!(SplitRatio::TwoThirds33.fractions(), (2.0 / 3.0, 1.0 / 3.0));
        // landscape 67/33
        let s = Split {
            ratio: SplitRatio::TwoThirds33,
            landscape: true,
        };
        let (a, b, d) = s.rects((0.0, 0.0, 800.0, 1280.0));
        // 2/3 of (800-10)=526.67→527, b=263
        assert!((a.2 - 527.0).abs() <= 1.0, "{a:?}");
        assert!((a.2 + d.2 + b.2 - 800.0).abs() < 1e-6);
        assert_eq!(d.2, DIVIDER_PX);
        // portrait 50/50
        let s = Split {
            ratio: SplitRatio::Half,
            landscape: false,
        };
        let (a, b, _d) = s.rects((0.0, 0.0, 600.0, 900.0));
        assert!((a.3 - b.3).abs() <= 1.0);
    }

    #[test]
    fn split_snap_and_close_side() {
        // GM8 acceptance shape: two apps 67/33 via divider drag (landscape)
        assert_eq!(
            SplitRatio::snap(2.0 / 3.0, true),
            SplitSnap::Ratio(SplitRatio::TwoThirds33)
        );
        assert_eq!(
            SplitRatio::snap(1.0 / 3.0, true),
            SplitSnap::Ratio(SplitRatio::Third67)
        );
        assert_eq!(
            SplitRatio::snap(0.5, true),
            SplitSnap::Ratio(SplitRatio::Half)
        );
        assert_eq!(
            SplitRatio::snap(0.5, false),
            SplitSnap::Ratio(SplitRatio::Half)
        ); // portrait 50/50 only
        // dragging past 15% closes that side
        assert_eq!(SplitRatio::snap(0.10, true), SplitSnap::CloseLeft);
        assert_eq!(SplitRatio::snap(0.90, true), SplitSnap::CloseRight);
        assert_eq!(
            SplitRatio::snap(0.16, true),
            SplitSnap::Ratio(SplitRatio::Third67)
        );
    }

    #[test]
    fn slide_over() {
        let area = (0.0, 0.0, 1280.0, 800.0);
        let mut so = SlideOver {
            side: SlideOverSide::Right,
            stashed: false,
        };
        let r = so.rect(area);
        assert_eq!(r.2, SLIDE_OVER_WIDTH_PX);
        assert_eq!(r.3, 800.0 - 24.0);
        assert!((r.0 - (1280.0 - 12.0 - 375.0)).abs() < 1e-9);
        // own mini home bar; stash
        so.stash();
        let r = so.rect(area);
        assert_eq!(r.2, SLIDE_OVER_STASH_TAB_PX); // 4pt tab remains
        assert_eq!(r.0, 1280.0 - SLIDE_OVER_STASH_TAB_PX);
        so.restore();
        assert_eq!(so.rect(area).2, SLIDE_OVER_WIDTH_PX);
    }

    #[test]
    fn floating() {
        let mut f = FloatingStage::default();
        assert!(f.add((0.0, 0.0, 100.0, 100.0)));
        assert!(f.windows[0].rect.2 >= FLOATING_MIN_W_PX); // clamped min
        for _ in 0..FLOATING_MAX {
            f.add((0.0, 0.0, 400.0, 400.0));
        }
        assert!(f.len() <= FLOATING_MAX);
        assert!(!f.add((0.0, 0.0, 400.0, 400.0))); // ≤4
    }

    #[test]
    fn entry_zones() {
        assert_eq!(entry_zone(0.1), EntryZone::SplitLeft);
        assert_eq!(entry_zone(0.25), EntryZone::SplitLeft);
        assert_eq!(entry_zone(0.5), EntryZone::Float); // centre floats
        assert_eq!(entry_zone(0.75), EntryZone::SplitRight);
        assert_eq!(entry_zone(0.9), EntryZone::SplitRight);
    }
}
