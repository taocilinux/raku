//! Ember (island) + Live tasks (design §3.4).
//!
//! Ember is a pill centred under the status bar (or around the camera
//! cutout when the device TOML has `cutout_rect`). Compact `126x36`,
//! expanded `360x84`, full `360x180`, radius `h/2` then `40`, spring
//! `ember` `(0.45, 0.76)`, black-ink fill `#141210` in both schemes
//! (merges with cutouts; T0 same).
//!
//! Live tasks come over D-Bus **`org.taoci.Glaze.LiveTasks1`** (served
//! by `glaze-service`, rendered by the shell; **external**; see
//! `docs/external/gm4-system-surfaces.md`). This module is the portable
//! model + state machine; D-Bus serving is external.
//!
//! - `Start(app_id s, template s, fields a{sv}) → id s`;
//! - `Update(id, fields)` limited to **1 Hz per task**;
//! - `End(id, linger_s)`;
//! - templates `timer`, `progress`, `media`, `call`, `navigation`,
//!   `record`;
//! - `timer`: monotonic `deadline_ms`, **shell counts down itself**,
//!   **0 app wakeups**;
//! - `record` (mic/camera/screen in use): **always shown, privacy
//!   indicator, not dismissible**;
//! - max **2** tasks visible (compact split left/right); others on the
//!   lock-screen list;
//! - `media` auto from MPRIS, no app call needed (external).
//!
//! Interaction: tap → expand; long-press → full with actions; tap
//! outside → compact. Seconds digits update only while screen on and
//! Ember visible (§6.8).

use crate::motion::{self, SpringParams};
use crate::theme::Color;

/// Ember spring `(0.45, 0.76)` ([`motion::EMBER`]).
pub const EMBER_SPRING: SpringParams = motion::EMBER;
/// Compact size, pt (§3.4, §11.2).
pub const COMPACT_W_PX: f64 = 126.0;
pub const COMPACT_H_PX: f64 = 36.0;
/// Expanded size, pt.
pub const EXPANDED_W_PX: f64 = 360.0;
pub const EXPANDED_H_PX: f64 = 84.0;
/// Full size, pt.
pub const FULL_W_PX: f64 = 360.0;
pub const FULL_H_PX: f64 = 180.0;
/// Radius compact `h/2`, expanded/full `40`.
pub const RADIUS_EXPANDED_PX: f64 = 40.0;
/// Top inset under status bar, pt (§11.2 reference).
pub const TOP_INSET_PX: f64 = 8.0;
/// Reference compact x on 390 pt phone (§11.2): 132.
pub const COMPACT_X_REFERENCE_PX: f64 = 132.0;
/// Black-ink fill `#141210`, both schemes (§3.4).
pub const FILL: Color = Color::rgb(0x14, 0x12, 0x10);
/// Update rate limit per task, ms (`Update` ≤ 1 Hz).
pub const UPDATE_MIN_INTERVAL_MS: u64 = 1000;
/// Max tasks visible compact (split left/right); rest on lock list.
pub const MAX_VISIBLE: usize = 2;
/// `End` default linger, s.
pub const DEFAULT_LINGER_S: f64 = 0.0;

/// Live-task template (§3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Template {
    /// Monotonic `deadline_ms`; shell counts down; 0 app wakeups.
    Timer,
    /// `0..1` + label.
    Progress,
    /// Auto from MPRIS, no app call needed (external).
    Media,
    Call,
    /// Maneuver glyph + distance.
    Navigation,
    /// Mic/camera/screen in use: always shown, privacy, not dismissible.
    Record,
}

impl Template {
    pub fn from_name(s: &str) -> Option<Template> {
        Some(match s {
            "timer" => Template::Timer,
            "progress" => Template::Progress,
            "media" => Template::Media,
            "call" => Template::Call,
            "navigation" => Template::Navigation,
            "record" => Template::Record,
            _ => return None,
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Template::Timer => "timer",
            Template::Progress => "progress",
            Template::Media => "media",
            Template::Call => "call",
            Template::Navigation => "navigation",
            Template::Record => "record",
        }
    }

    /// `record` is always shown and not dismissible (§3.4).
    pub const fn always_shown(self) -> bool {
        matches!(self, Template::Record)
    }
}

/// Fields carried with `Start`/`Update` (subset of `a{sv}` relevant to
/// rendering; unknown keys preserved by caller).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fields {
    /// `timer`: monotonic `deadline_ms`.
    pub deadline_ms: Option<u64>,
    /// `progress`: `0..1`.
    pub progress: Option<f64>,
    pub label: Option<String>,
    /// `navigation`: maneuver glyph + distance.
    pub maneuver: Option<String>,
    pub distance: Option<String>,
    /// `media`.
    pub title: Option<String>,
    pub artist: Option<String>,
    /// `record`: what's in use.
    pub record: Option<RecordKind>,
    /// `call`.
    pub caller: Option<String>,
}

/// Privacy indicator source for `record`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordKind {
    Mic,
    Camera,
    Screen,
}

/// One live task.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveTask {
    pub id: String,
    pub app_id: String,
    pub template: Template,
    pub fields: Fields,
    /// `End(id, linger_s)`: keep visible `linger_s` then remove.
    pub linger_s: Option<f64>,
    pub ended: bool,
    /// Last accepted `Update` time, ms (1 Hz rate limit).
    last_update_ms: Option<u64>,
    /// dismissed flag; `record` cannot be dismissed.
    dismissed: bool,
}

impl LiveTask {
    fn new(id: String, app_id: String, template: Template, fields: Fields) -> Self {
        Self {
            id,
            app_id,
            template,
            fields,
            linger_s: None,
            ended: false,
            last_update_ms: None,
            dismissed: false,
        }
    }

    /// `Update(id, fields)` limited to 1 Hz per task. Returns whether
    /// applied. `now_ms` monotonic.
    pub fn update(&mut self, fields: Fields, now_ms: u64) -> bool {
        if self.ended {
            return false;
        }
        if let Some(last) = self.last_update_ms {
            if now_ms.saturating_sub(last) < UPDATE_MIN_INTERVAL_MS {
                return false; // rate-limited
            }
        }
        merge_fields(&mut self.fields, fields);
        self.last_update_ms = Some(now_ms);
        true
    }

    /// `End(id, linger_s)`.
    pub fn end(&mut self, linger_s: f64) {
        self.ended = true;
        self.linger_s = Some(linger_s);
    }

    /// `timer`: milliseconds remaining; `None` for non-timer or no
    /// deadline. `0` at/past deadline. Shell computes; 0 app wakeups.
    pub fn timer_remaining_ms(&self, now_ms: u64) -> Option<u64> {
        if self.template != Template::Timer {
            return None;
        }
        let dl = self.fields.deadline_ms?;
        Some(dl.saturating_sub(now_ms))
    }

    /// `progress` clamped `0..1`.
    pub fn progress(&self) -> Option<f64> {
        self.fields.progress.map(|p| p.clamp(0.0, 1.0))
    }

    /// Visible compact? `record` always; dismissed non-record hidden.
    pub fn visible(&self) -> bool {
        if self.template.always_shown() {
            return true;
        }
        !self.dismissed
    }

    /// `record` privacy indicator.
    pub fn privacy_indicator(&self) -> bool {
        self.template.always_shown()
    }

    /// Dismiss a card; `record` cannot be dismissed (§3.4).
    pub fn dismiss(&mut self) -> bool {
        if self.template.always_shown() {
            return false;
        }
        self.dismissed = true;
        true
    }

    /// Seconds digits update only while screen on + Ember visible (§6.8).
    pub fn seconds_tick(screen_on: bool, ember_visible: bool) -> bool {
        screen_on && ember_visible
    }
}

fn merge_fields(dst: &mut Fields, src: Fields) {
    if src.deadline_ms.is_some() {
        dst.deadline_ms = src.deadline_ms;
    }
    if src.progress.is_some() {
        dst.progress = src.progress;
    }
    if src.label.is_some() {
        dst.label = src.label;
    }
    if src.maneuver.is_some() {
        dst.maneuver = src.maneuver;
    }
    if src.distance.is_some() {
        dst.distance = src.distance;
    }
    if src.title.is_some() {
        dst.title = src.title;
    }
    if src.artist.is_some() {
        dst.artist = src.artist;
    }
    if src.record.is_some() {
        dst.record = src.record;
    }
    if src.caller.is_some() {
        dst.caller = src.caller;
    }
}

/// Ember presentation size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    #[default]
    Compact,
    Expanded,
    Full,
}

impl Size {
    /// `(w, h)` pt.
    pub const fn dims(self) -> (f64, f64) {
        match self {
            Size::Compact => (COMPACT_W_PX, COMPACT_H_PX),
            Size::Expanded => (EXPANDED_W_PX, EXPANDED_H_PX),
            Size::Full => (FULL_W_PX, FULL_H_PX),
        }
    }

    /// Corner radius: `h/2` compact, `40` expanded/full.
    pub fn radius(self) -> f64 {
        let (_, h) = self.dims();
        match self {
            Size::Compact => h / 2.0,
            _ => RADIUS_EXPANDED_PX,
        }
    }
}

/// Live task store + Ember state machine.
#[derive(Debug, Clone, Default)]
pub struct Ember {
    tasks: Vec<LiveTask>,
    size: Size,
    next_id: u64,
}

impl Ember {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// `Start(app_id, template, fields) → id`.
    pub fn start(&mut self, app_id: &str, template: Template, fields: Fields) -> String {
        let id = format!("task-{}", self.next_id);
        self.next_id += 1;
        self.tasks.push(LiveTask::new(
            id.clone(),
            app_id.to_string(),
            template,
            fields,
        ));
        id
    }

    /// `Update(id, fields)` 1 Hz per task. `now_ms` monotonic.
    pub fn update(&mut self, id: &str, fields: Fields, now_ms: u64) -> bool {
        self.tasks
            .iter_mut()
            .find(|t| t.id == id)
            .map(|t| t.update(fields, now_ms))
            .unwrap_or(false)
    }

    /// `End(id, linger_s)`. `record`... ended still privacy until removed.
    pub fn end(&mut self, id: &str, linger_s: f64) -> bool {
        match self.tasks.iter_mut().find(|t| t.id == id) {
            Some(t) => {
                t.end(linger_s);
                true
            }
            None => false,
        }
    }

    /// Remove `end`ed tasks whose linger has elapsed. `ended_at` supplied
    /// by caller clock. Simple: `sweep` removes `ended` tasks with
    /// `linger_s == 0`. (`record` not auto-removed while active.)
    pub fn sweep_ended(&mut self) {
        self.tasks
            .retain(|t| !(t.ended && t.linger_s.unwrap_or(0.0) <= 0.0));
    }

    pub fn get(&self, id: &str) -> Option<&LiveTask> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn tasks(&self) -> &[LiveTask] {
        &self.tasks
    }

    /// Visible tasks, records first (privacy), max [`MAX_VISIBLE`]
    /// compact; `record` always shown. Lock-screen list uses
    /// [`Self::overflow`].
    pub fn visible(&self) -> Vec<&LiveTask> {
        let mut v: Vec<&LiveTask> = self.tasks.iter().filter(|t| t.visible()).collect();
        // record (privacy) first; `record` always shown
        v.sort_by_key(|t| !t.template.always_shown());
        v
    }

    /// Max [`MAX_VISIBLE`] compact; records always + rest on lock list.
    pub fn compact(&self) -> (Vec<&LiveTask>, Vec<&LiveTask>) {
        let mut shown = Vec::new();
        let mut overflow = Vec::new();
        for t in self.visible() {
            if t.template.always_shown() || shown.len() < MAX_VISIBLE {
                shown.push(t);
            } else {
                overflow.push(t);
            }
        }
        (shown, overflow)
    }

    /// Dismiss a task card; `record` cannot be dismissed (§3.4).
    pub fn dismiss(&mut self, id: &str) -> bool {
        self.tasks
            .iter_mut()
            .find(|t| t.id == id)
            .map(|t| t.dismiss())
            .unwrap_or(false)
    }

    /// Tasks for the lock-screen list (overflow beyond [`MAX_VISIBLE`]).
    pub fn overflow(&self) -> Vec<&LiveTask> {
        self.compact().1
    }

    /// Tap → expand; long-press → full; tap outside → compact (§3.4).
    pub fn on_tap(&mut self) {
        self.size = match self.size {
            Size::Compact => Size::Expanded,
            _ => Size::Compact, // tap outside compact handled by caller; toggle
        };
    }

    pub fn on_long_press(&mut self) {
        self.size = Size::Full;
    }

    pub fn on_tap_outside(&mut self) {
        self.size = Size::Compact;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_design() {
        assert_eq!((COMPACT_W_PX, COMPACT_H_PX), (126.0, 36.0));
        assert_eq!((EXPANDED_W_PX, EXPANDED_H_PX), (360.0, 84.0));
        assert_eq!((FULL_W_PX, FULL_H_PX), (360.0, 180.0));
        assert_eq!(Size::Compact.radius(), 18.0); // h/2
        assert_eq!(Size::Expanded.radius(), 40.0);
        assert_eq!(Size::Full.radius(), 40.0);
        assert_eq!(EMBER_SPRING, SpringParams::new(0.45, 0.76));
        assert_eq!(FILL.to_hex(), "#141210");
        assert_eq!(MAX_VISIBLE, 2);
        assert_eq!(UPDATE_MIN_INTERVAL_MS, 1000);
    }

    #[test]
    fn template_names() {
        for t in [
            Template::Timer,
            Template::Progress,
            Template::Media,
            Template::Call,
            Template::Navigation,
            Template::Record,
        ] {
            assert_eq!(Template::from_name(t.name()), Some(t));
        }
        assert_eq!(Template::from_name("nope"), None);
        assert!(Template::Record.always_shown());
        assert!(!Template::Timer.always_shown());
    }

    #[test]
    fn start_update_end_ids() {
        let mut e = Ember::new();
        let id = e.start(
            "com.example.timer",
            Template::Timer,
            Fields {
                deadline_ms: Some(60_000),
                ..Default::default()
            },
        );
        assert!(!id.is_empty());
        assert!(e.get(&id).is_some());
        // update 1Hz
        assert!(e.update(
            &id,
            Fields {
                progress: Some(0.5),
                ..Default::default()
            },
            0
        ));
        assert!(!e.update(
            &id,
            Fields {
                progress: Some(0.9),
                ..Default::default()
            },
            500
        )); // too soon
        assert!(e.update(
            &id,
            Fields {
                progress: Some(0.9),
                ..Default::default()
            },
            1000
        ));
        assert!(e.end(&id, 0.0));
        e.sweep_ended();
        assert!(e.get(&id).is_none());
        // unknown id
        assert!(!e.update("nope", Fields::default(), 5000));
    }

    #[test]
    fn update_rate_limit_1hz() {
        let mut e = Ember::new();
        let id = e.start("a", Template::Progress, Fields::default());
        assert!(e.update(
            &id,
            Fields {
                progress: Some(0.1),
                ..Default::default()
            },
            100
        ));
        assert!(!e.update(
            &id,
            Fields {
                progress: Some(0.2),
                ..Default::default()
            },
            999
        ));
        assert!(e.update(
            &id,
            Fields {
                progress: Some(0.2),
                ..Default::default()
            },
            1100
        ));
        // progress merged + clamped
        assert_eq!(e.get(&id).unwrap().progress(), Some(0.2));
    }

    #[test]
    fn timer_counts_down_shell_no_wakeups() {
        // GM4: timer template; monotonic deadline_ms; shell counts down itself.
        let mut e = Ember::new();
        let id = e.start(
            "a",
            Template::Timer,
            Fields {
                deadline_ms: Some(5_000),
                ..Default::default()
            },
        );
        let t = e.get(&id).unwrap();
        assert_eq!(t.timer_remaining_ms(0), Some(5_000));
        assert_eq!(t.timer_remaining_ms(2_000), Some(3_000));
        assert_eq!(t.timer_remaining_ms(5_000), Some(0));
        assert_eq!(t.timer_remaining_ms(9_999), Some(0)); // saturating
        // no app `Update` needed for countdown
        assert_eq!(e.tasks().len(), 1);
    }

    #[test]
    fn record_always_shown_not_dismissible() {
        let mut e = Ember::new();
        let id = e.start(
            "camera",
            Template::Record,
            Fields {
                record: Some(RecordKind::Camera),
                ..Default::default()
            },
        );
        assert!(!e.dismiss(&id)); // record cannot be dismissed
        let t = e.get(&id).unwrap();
        assert!(t.visible());
        assert!(t.privacy_indicator());
        // record appears in visible + compact shown even with 2 others
        e.start("a", Template::Timer, Fields::default());
        e.start("b", Template::Timer, Fields::default());
        let (shown, _overflow) = e.compact();
        assert!(shown.iter().any(|t| t.id == id));
    }

    #[test]
    fn max_two_visible_overflow_lock_list() {
        let mut e = Ember::new();
        e.start("a", Template::Timer, Fields::default());
        e.start("b", Template::Progress, Fields::default());
        e.start("c", Template::Media, Fields::default());
        let (shown, overflow) = e.compact();
        assert_eq!(shown.len(), 2);
        assert_eq!(overflow.len(), 1);
        assert_eq!(e.overflow().len(), 1); // rest on lock-screen list
    }

    #[test]
    fn size_machine_tap_longpress_outside() {
        let mut e = Ember::new();
        assert_eq!(e.size(), Size::Compact);
        e.on_tap();
        assert_eq!(e.size(), Size::Expanded);
        e.on_long_press();
        assert_eq!(e.size(), Size::Full);
        e.on_tap_outside();
        assert_eq!(e.size(), Size::Compact);
    }

    #[test]
    fn seconds_tick_only_screen_on_and_visible() {
        assert!(LiveTask::seconds_tick(true, true));
        assert!(!LiveTask::seconds_tick(false, true));
        assert!(!LiveTask::seconds_tick(true, false));
        assert!(!LiveTask::seconds_tick(false, false));
    }
}
