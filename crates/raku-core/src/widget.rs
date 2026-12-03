//! Widgets1 timeline model (design §2.2; GM7).
//!
//! **No app code in the shell.** Widgets are declarative templates
//! filled with data. D-Bus **`org.taoci.Glaze.Widgets1`** on session
//! bus (served by `glaze-service`, **external**; `docs/external/
//! gm7-widgets-shelf-search.md`). Home placement + reflow in
//! `raku-core::layout`; this is the portable timeline + refresh +
//! deep-link model.
//!
//! - `RegisterKind(app_id s, kind s, sizes as, template s)`;
//! - `PushTimeline(instance s, entries a(xa{sv}))` entries
//!   `(unix_ms, fields)`; **shell swaps entries at timestamps itself,
//!   no app wakeups**;
//! - `RequestRefresh(instance s)` → `RefreshWanted(instance)`, rate
//!   **1 per 15 min per instance** (foreground app unlimited);
//! - deep link `fields["action"] = "app_id:action-name"` →
//!   `org.freedesktop.Application.ActivateAction`.
//!
//! Sizes small 2x2 / medium 4x2 / large 4x4 / extra-large 8x4 tablet
//! (`layout::WidgetSize`); templates `glance`/`gauge`/`photo`/`list`/
//! `media`/`calendar` (`layout::WidgetTemplate`). **Stacks** ≤10 one
//! size, vertical swipe, **4pt dot rail**; smart rotation off.
//! Geometry §11.2/§11.5 (`layout`). Built-in sources
//! (clock/battery/calendar/weather/media/photos) external.
//!
//! **GM7 acceptance**: timeline swaps entries on time with app stopped
//! (in-repo model; `Widgets1` server external).

/// Refresh rate limit per instance, ms (1 per 15 min; foreground
/// unlimited).
pub const REFRESH_MIN_INTERVAL_MS: u64 = 15 * 60 * 1000;
/// Stack max widgets (≤10 one size).
pub const STACK_MAX: usize = 10;
/// Stack dot rail width, pt.
pub const STACK_DOT_PX: f64 = 4.0;
/// Stack dot pitch, pt.
pub const STACK_DOT_PITCH_PX: f64 = 10.0;
/// Smart rotation default off.
pub const SMART_ROTATION_DEFAULT: bool = false;
/// Widget radius phone/tablet, pt (§1.5, §11.2/11.5).
pub const WIDGET_RADIUS_PHONE_PX: f64 = 22.0;
pub const WIDGET_RADIUS_TABLET_PX: f64 = 24.0;
/// Widget `fields["action"]`.
pub const ACTION_FIELD: &str = "action";
/// Deep-link separator `app_id:action-name`.
pub const ACTION_SEP: char = ':';
/// `org.freedesktop.Application.ActivateAction`.
pub const ACTIVATE_ACTION_METHOD: &str = "org.freedesktop.Application.ActivateAction";

/// Kind registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindRegistration {
    pub app_id: String,
    pub kind: String,
    pub sizes: Vec<crate::layout::WidgetSize>,
    pub template: crate::layout::WidgetTemplate,
}

/// One timeline field value (`a{sv}` subset; unknown preserved by caller).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

pub type Fields = std::collections::BTreeMap<String, Value>;

/// One timeline entry `(unix_ms, fields)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub unix_ms: i64,
    pub fields: Fields,
}

/// A widget instance timeline. `current` picked by time; app need not
/// run (`app stopped`).
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub instance: String,
    /// sorted by `unix_ms` ascending.
    entries: Vec<Entry>,
    last_refresh_request_ms: Option<u64>,
}

impl Timeline {
    pub fn new(instance: &str) -> Self {
        Self {
            instance: instance.to_string(),
            entries: Vec::new(),
            last_refresh_request_ms: None,
        }
    }

    /// `PushTimeline`. Replaces; sorts; dedups timestamps (later wins).
    pub fn push_timeline(&mut self, mut entries: Vec<Entry>) {
        entries.sort_by_key(|e| e.unix_ms);
        // dedup equal timestamps keeping last pushed
        let mut out: Vec<Entry> = Vec::with_capacity(entries.len());
        for e in entries {
            if let Some(last) = out.last_mut()
                && last.unix_ms == e.unix_ms
            {
                *last = e;
                continue;
            }
            out.push(e);
        }
        self.entries = out;
    }

    /// Append entries + re-sort.
    pub fn add(&mut self, e: Entry) {
        self.entries.push(e);
        self.entries.sort_by_key(|e| e.unix_ms);
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Entry active at `now_ms` (latest `unix_ms <= now`); `None` if
    /// none yet. **Shell swaps at timestamps; no app wakeups.**
    pub fn current(&self, now_ms: i64) -> Option<&Entry> {
        self.entries.iter().rev().find(|e| e.unix_ms <= now_ms)
    }

    /// Next entry after `now_ms` (for scheduling a redraw timer).
    pub fn next(&self, now_ms: i64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.unix_ms > now_ms)
    }

    /// `fields["action"]` deep link → `(app_id, action_name)`.
    pub fn action(entry: &Entry) -> Option<(String, String)> {
        match entry.fields.get(ACTION_FIELD) {
            Some(Value::Str(s)) => s
                .split_once(ACTION_SEP)
                .map(|(a, b)| (a.to_string(), b.to_string())),
            _ => None,
        }
    }

    /// `RequestRefresh(instance)` rate limit: 1/15min/instance;
    /// foreground app unlimited. `now_ms` monotonic. Returns whether to
    /// emit `RefreshWanted`.
    pub fn request_refresh(&mut self, now_ms: u64, foreground: bool) -> bool {
        if foreground {
            self.last_refresh_request_ms = Some(now_ms);
            return true;
        }
        match self.last_refresh_request_ms {
            Some(last) if now_ms.saturating_sub(last) < REFRESH_MIN_INTERVAL_MS => false,
            _ => {
                self.last_refresh_request_ms = Some(now_ms);
                true
            }
        }
    }
}

/// Widget stack (≤10, one size; vertical swipe; 4pt dot rail).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stack {
    pub widget_ids: Vec<String>,
    pub current: usize,
    pub size: Option<crate::layout::WidgetSize>,
}

impl Stack {
    pub fn push(&mut self, id: &str, size: crate::layout::WidgetSize) -> bool {
        if self.size.map(|s| s != size).unwrap_or(false) || self.widget_ids.len() >= STACK_MAX {
            return false;
        }
        self.size = Some(size);
        self.widget_ids.push(id.to_string());
        true
    }

    pub fn len(&self) -> usize {
        self.widget_ids.len()
    }
    pub fn is_empty(&self) -> bool {
        self.widget_ids.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{WidgetSize, WidgetTemplate};

    fn f(k: &str, v: Value) -> Fields {
        let mut m = Fields::new();
        m.insert(k.to_string(), v);
        m
    }

    #[test]
    fn timeline_swaps_on_time_app_stopped() {
        // GM7 acceptance model: app stopped; shell swaps entries at timestamps.
        let mut t = Timeline::new("w");
        t.push_timeline(vec![
            Entry {
                unix_ms: 1000,
                fields: f("label", Value::Str("a".into())),
            },
            Entry {
                unix_ms: 2000,
                fields: f("label", Value::Str("b".into())),
            },
            Entry {
                unix_ms: 3000,
                fields: f("label", Value::Str("c".into())),
            },
        ]);
        assert!(t.current(999).is_none());
        assert_eq!(
            t.current(1000).unwrap().fields["label"],
            Value::Str("a".into())
        );
        assert_eq!(
            t.current(2500).unwrap().fields["label"],
            Value::Str("b".into())
        );
        assert_eq!(
            t.current(99999).unwrap().fields["label"],
            Value::Str("c".into())
        );
        assert_eq!(t.next(1500).unwrap().unix_ms, 2000);
        assert!(t.next(99999).is_none());
    }

    #[test]
    fn push_timeline_sorts_dedups() {
        let mut t = Timeline::new("w");
        t.push_timeline(vec![
            Entry {
                unix_ms: 2000,
                fields: f("x", Value::Int(1)),
            },
            Entry {
                unix_ms: 1000,
                fields: f("x", Value::Int(2)),
            },
            Entry {
                unix_ms: 2000,
                fields: f("x", Value::Int(3)),
            }, // same ts, later wins
        ]);
        assert_eq!(t.entries().len(), 2);
        assert_eq!(t.entries()[0].unix_ms, 1000);
        assert_eq!(t.entries()[1].fields["x"], Value::Int(3));
    }

    #[test]
    fn refresh_rate_limit() {
        let mut t = Timeline::new("w");
        assert!(t.request_refresh(0, false));
        assert!(!t.request_refresh(1000, false)); // within 15min
        assert!(t.request_refresh(REFRESH_MIN_INTERVAL_MS + 1, false));
        // foreground unlimited
        assert!(t.request_refresh(REFRESH_MIN_INTERVAL_MS + 2, true));
        assert!(t.request_refresh(REFRESH_MIN_INTERVAL_MS + 3, true));
        assert_eq!(REFRESH_MIN_INTERVAL_MS, 15 * 60 * 1000);
    }

    #[test]
    fn deep_link_action() {
        let e = Entry {
            unix_ms: 0,
            fields: f(ACTION_FIELD, Value::Str("org.taoci.Notes:new".into())),
        };
        assert_eq!(
            Timeline::action(&e),
            Some(("org.taoci.Notes".into(), "new".into()))
        );
        assert_eq!(
            ACTIVATE_ACTION_METHOD,
            "org.freedesktop.Application.ActivateAction"
        );
        let e2 = Entry {
            unix_ms: 0,
            fields: Fields::new(),
        };
        assert_eq!(Timeline::action(&e2), None);
    }

    #[test]
    fn sizes_templates_stacks() {
        assert_eq!(WidgetSize::Small.phone_span().w, 2);
        assert_eq!(
            WidgetSize::Medium.phone_span(),
            crate::layout::Span { w: 4, h: 2 }
        );
        assert_eq!(
            WidgetSize::Large.phone_span(),
            crate::layout::Span { w: 4, h: 4 }
        );
        assert_eq!(
            WidgetSize::ExtraLarge.tablet_span(),
            crate::layout::Span { w: 8, h: 4 }
        );
        let _ = WidgetTemplate::Glance;
        let mut s = Stack::default();
        assert!(s.push("a", WidgetSize::Small));
        assert!(!s.push("b", WidgetSize::Medium)); // one size
        assert!(s.push("b", WidgetSize::Small));
        for i in 0..STACK_MAX {
            s.push(&format!("x{i}"), WidgetSize::Small);
        }
        assert!(s.len() <= STACK_MAX);
        assert_eq!(STACK_DOT_PX, 4.0);
        assert_eq!(STACK_DOT_PITCH_PX, 10.0);
    }
}
