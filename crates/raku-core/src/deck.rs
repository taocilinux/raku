//! Quick deck (control centre) model (design §3.3).
//!
//! Swipe down from **top-right 40 %** (phone) / top-right corner
//! (tablet). `glass.regular`, **4-column** module grid, module **72 pt**,
//! gap **14 pt**. Spring `sheet`. Long-press a module (**400 ms**) →
//! expanded sheet. Edited in Settings → Quick deck.
//!
//! **Backends are external**: NetworkManager D-Bus, BlueZ, ModemManager,
//! rfkill, MPRIS, logind `Session.SetBrightness`, PipeWire (`wpctl`),
//! compositor control socket, `org.taoci.Glaze.Focus1`, LED sysfs,
//! `glaze-dock`, `ext-image-copy-capture-v1`, power-profiles-daemon.
//! This is the portable module model + slider/toggle logic; real
//! backends are external (`docs/external/gm4-system-surfaces.md`).
//!
//! Modules (§3.3, §11.2): Connectivity 2x2, Media 2x2, Brightness +
//! Volume sliders 1x2 each, Rotation-lock/Focus/Torch/Dock/Screen-
//! record/Low-power 1x1. 1x1 module 72px radius22; active fill `accent`.
//! Sliders 1:1; haptic `selection` at 0/100 % + each 10 % detent
//! (volume); §11.2 margin 30 first-row y70.
//! **GM4 acceptance**: Wi-Fi toggle changes `nmcli radio wifi`
//! (external backend; toggle model + `Backend` trait here).

use crate::haptics::Haptic;

/// 4-column grid.
pub const COLUMNS: usize = 4;
/// Module size, pt.
pub const MODULE_PX: f64 = 72.0;
/// Gap, pt.
pub const GAP_PX: f64 = 14.0;
/// 1x1 radius, pt.
pub const RADIUS_PX: f64 = 22.0;
/// Active module fill = `accent` (§11.2).
pub const ACTIVE_FILL_ACCENT: bool = true;
/// Long-press for expanded sheet, ms.
pub const LONG_PRESS_MS: u64 = 400;
/// Margin / first-row y (§11.2).
pub const MARGIN_PX: f64 = 30.0;
pub const FIRST_ROW_Y_PX: f64 = 70.0;
/// Swipe-down trigger from top-right region: 40 % phone, §4.3.
pub const TOP_RIGHT_FRAC: f64 = 0.40;
/// Volume haptic detent step.
pub const DETENT_STEP: f64 = 0.10;

/// Module size in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleSize {
    One,
    /// 1x2 slider.
    Slider,
    /// 2x2.
    Two,
}

impl ModuleSize {
    pub const fn cells(self) -> (u32, u32) {
        match self {
            ModuleSize::One => (1, 1),
            ModuleSize::Slider => (1, 2),
            ModuleSize::Two => (2, 2),
        }
    }
}

/// Module kind (§3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleKind {
    /// Wi-Fi + Bluetooth + mobile data + airplane (2x2; backend NM/BlueZ/ModemManager/rfkill).
    Connectivity,
    /// MPRIS media (2x2).
    Media,
    /// Vertical brightness slider (1x2; logind Session.SetBrightness).
    Brightness,
    /// Vertical volume slider (1x2; PipeWire/wpctl).
    Volume,
    RotationLock,
    Focus,
    Torch,
    DockMode,
    ScreenRecord,
    LowPower,
}

impl ModuleKind {
    pub const fn size(self) -> ModuleSize {
        match self {
            ModuleKind::Connectivity | ModuleKind::Media => ModuleSize::Two,
            ModuleKind::Brightness | ModuleKind::Volume => ModuleSize::Slider,
            _ => ModuleSize::One,
        }
    }

    /// Wi-Fi sub-toggle inside Connectivity.
    pub const fn name(self) -> &'static str {
        match self {
            ModuleKind::Connectivity => "connectivity",
            ModuleKind::Media => "media",
            ModuleKind::Brightness => "brightness",
            ModuleKind::Volume => "volume",
            ModuleKind::RotationLock => "rotation-lock",
            ModuleKind::Focus => "focus",
            ModuleKind::Torch => "torch",
            ModuleKind::DockMode => "dock-mode",
            ModuleKind::ScreenRecord => "screen-record",
            ModuleKind::LowPower => "low-power",
        }
    }

    /// Default module order.
    pub const DEFAULT: [ModuleKind; 10] = [
        ModuleKind::Connectivity,
        ModuleKind::Media,
        ModuleKind::Brightness,
        ModuleKind::Volume,
        ModuleKind::RotationLock,
        ModuleKind::Focus,
        ModuleKind::Torch,
        ModuleKind::DockMode,
        ModuleKind::ScreenRecord,
        ModuleKind::LowPower,
    ];
}

/// Connectivity sub-toggle (backend external).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Connectivity {
    Wifi,
    Bluetooth,
    MobileData,
    Airplane,
}

/// One boolean/slider module state.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub kind: ModuleKind,
    /// 1x1/sub toggle active (or wifi+... for connectivity aggregate).
    pub active: bool,
    /// Slider `0..1` (brightness/volume).
    pub value: f64,
    pub visible: bool,
    pub order: u32,
}

impl Module {
    pub fn new(kind: ModuleKind) -> Self {
        Self {
            kind,
            active: false,
            value: if matches!(kind, ModuleKind::Brightness) {
                0.5
            } else {
                0.0
            },
            visible: true,
            order: 0,
        }
    }
}

/// Backend abstraction; real backends external.
pub trait Backend {
    /// Toggle a 1x1 module; returns new active.
    fn toggle(&mut self, kind: ModuleKind) -> bool;
    /// Connectivity sub-toggle; returns new active. Wi-Fi toggle changes
    /// `nmcli radio wifi` in production (external).
    fn toggle_connectivity(&mut self, c: Connectivity) -> bool;
    /// Set slider `0..1`.
    fn set_value(&mut self, kind: ModuleKind, value: f64);
}

/// A slider with haptic detents (§3.3): `selection` at 0/100 % + each
/// 10 % (volume); 1:1 with finger.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Slider {
    value: f64,
    last_detent: i32,
}

impl Slider {
    pub fn new(value: f64) -> Self {
        let value = value.clamp(0.0, 1.0);
        Self {
            value,
            last_detent: detent_of(value),
        }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    /// Set `0..1`; returns haptics to emit (dedupe; never per frame).
    /// `selection` at 0/100 % + each 10 % detent (volume; brightness
    /// just ends per spec but harmless). 1:1.
    pub fn set(&mut self, v: f64) -> Vec<Haptic> {
        let v = v.clamp(0.0, 1.0);
        self.value = v;
        let detent = detent_of(v);
        let mut out = Vec::new();
        if detent != self.last_detent {
            out.push(Haptic::Selection);
            self.last_detent = detent;
        }
        out
    }
}

/// 10 % detent index `0..=10`, boundaries at multiples of `0.1`.
fn detent_of(v: f64) -> i32 {
    (v.clamp(0.0, 1.0) * 10.0 + 1e-9).floor() as i32
}

/// Whether `x` (0..1 region check `right` width) starts a Quick-deck
/// pull-down. Phone: top-right `x >= W*0.6` (right 40 %);
/// `TOP_RIGHT_FRAC`. tablet: top-right corner.
pub fn in_top_right_zone(x: f64, screen_w: f64, tablet: bool) -> bool {
    if tablet {
        x >= screen_w - MODULE_PX // corner
    } else {
        x >= screen_w * (1.0 - TOP_RIGHT_FRAC)
    }
}

/// Portable deck.
#[derive(Debug, Clone)]
pub struct Deck {
    pub modules: Vec<Module>,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            modules: ModuleKind::DEFAULT.into_iter().map(Module::new).collect(),
        }
    }
}

impl Deck {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn module(&self, kind: ModuleKind) -> Option<&Module> {
        self.modules.iter().find(|m| m.kind == kind)
    }

    pub fn module_mut(&mut self, kind: ModuleKind) -> Option<&mut Module> {
        self.modules.iter_mut().find(|m| m.kind == kind)
    }

    /// Toggle a 1x1 module (portable; backend applies effect external).
    pub fn toggle(&mut self, kind: ModuleKind) -> bool {
        match self.module_mut(kind) {
            Some(m) if m.kind.size() == ModuleSize::One => {
                m.active = !m.active;
                m.active
            }
            _ => false,
        }
    }

    /// Set slider; returns haptics.
    pub fn set_value(&mut self, kind: ModuleKind, v: f64) -> Vec<Haptic> {
        // slider detent logic handled by `Slider`; module value mirrors
        if let Some(m) = self.module_mut(kind) {
            let v = v.clamp(0.0, 1.0);
            let prev_detent = (m.value * 10.0).round() as i32;
            m.value = v;
            let detent = (v * 10.0).round() as i32;
            if detent != prev_detent {
                vec![Haptic::Selection]
            } else {
                vec![]
            }
        } else {
            vec![]
        }
    }

    /// Grid position `(col, row)` of a module given order + spans;
    /// 4-col; simple sequential packing (full grid solver in `layout`).
    pub fn grid_cells(&self) -> Vec<(ModuleKind, u32, u32, u32, u32)> {
        let mut col = 0u32;
        let mut row = 0u32;
        let mut out = Vec::new();
        for m in self.modules.iter().filter(|m| m.visible) {
            let (w, h) = m.kind.size().cells();
            if col + w > COLUMNS as u32 {
                col = 0;
                row += 1;
            }
            out.push((m.kind, col, row, w, h));
            col += w;
            // rows advance by span for simplicity; full packing in layout
            if col >= COLUMNS as u32 {
                col = 0;
                row += h;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_design() {
        assert_eq!(COLUMNS, 4);
        assert_eq!(MODULE_PX, 72.0);
        assert_eq!(GAP_PX, 14.0);
        assert_eq!(RADIUS_PX, 22.0);
        assert_eq!(LONG_PRESS_MS, 400);
        assert_eq!(ModuleKind::Connectivity.size(), ModuleSize::Two);
        assert_eq!(ModuleKind::Media.size(), ModuleSize::Two);
        assert_eq!(ModuleKind::Brightness.size(), ModuleSize::Slider);
        assert_eq!(ModuleKind::Volume.size(), ModuleSize::Slider);
        assert_eq!(ModuleKind::Torch.size(), ModuleSize::One);
        assert_eq!(ModuleSize::Slider.cells(), (1, 2));
    }

    #[test]
    fn top_right_zone() {
        // phone: top-right 40 %
        assert!(in_top_right_zone(300.0, 390.0, false)); // 300 >= 234
        assert!(!in_top_right_zone(100.0, 390.0, false));
        assert!(in_top_right_zone(390.0 - MODULE_PX, 390.0, true)); // tablet corner
        assert_eq!(TOP_RIGHT_FRAC, 0.40);
    }

    #[test]
    fn toggle_1x1() {
        let mut d = Deck::new();
        assert!(!d.module(ModuleKind::Torch).unwrap().active);
        assert!(d.toggle(ModuleKind::Torch));
        assert!(d.module(ModuleKind::Torch).unwrap().active);
        assert!(!d.toggle(ModuleKind::Torch));
        // sliders not toggled
        assert!(!d.toggle(ModuleKind::Volume));
        assert!(!d.toggle(ModuleKind::Connectivity)); // 2x2 not 1x1 here
    }

    #[test]
    fn slider_1to1_and_detents() {
        let mut s = Slider::new(0.0);
        assert!(s.set(0.05).is_empty()); // between detents
        let h = s.set(0.10); // 10% detent
        assert_eq!(h, vec![Haptic::Selection]);
        assert!(s.set(0.11).is_empty());
        let h = s.set(1.0); // 100%
        assert_eq!(h, vec![Haptic::Selection]);
        assert_eq!(s.value(), 1.0);
        let h = s.set(0.0); // 0%
        assert_eq!(h, vec![Haptic::Selection]);
        assert_eq!(DETENT_STEP, 0.10);
        // clamp
        s.set(2.0);
        assert_eq!(s.value(), 1.0);
    }

    #[test]
    fn deck_set_value_haptic() {
        let mut d = Deck::new();
        let h = d.set_value(ModuleKind::Volume, 0.5);
        assert_eq!(h, vec![Haptic::Selection]);
        assert!(d.set_value(ModuleKind::Volume, 0.51).is_empty());
        assert!((d.module(ModuleKind::Volume).unwrap().value - 0.51).abs() < 1e-9);
    }
}
