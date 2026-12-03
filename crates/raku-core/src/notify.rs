//! Notifications model (design §3.2).
//!
//! **Server**: `glaze-service::notifications` (freedesktop
//! `org.freedesktop.Notifications`) — **external**; this is the portable
//! shell model + policy; `notify-send` → banner. See
//! `docs/external/gm4-system-surfaces.md`.
//!
//! - **Banner**: top, 8 pt inset, `glass.ultrathin`→`thin`, radius 22,
//!   **4 s**, **8 s with actions**, **persistent `urgency=critical`**;
//!   swipe up dismisses, pull down expands actions + inline reply; max
//!   **1 banner visible**, queue **coalesces per app**. Geometry §11.2
//!   (card 358x80, x16, icon32, stack step 8).
//! - **Centre**: swipe down from top-left 60 % of status bar; grouped
//!   by app (stack 3 offset cards, 8 pt step); "Clear" per group; time
//!   sections **Today** / **Earlier**. Centre `glass.regular`.
//! - **Focus modes** `Do not disturb`, `Sleep`, `Work`: per-app allow
//!   lists, schedule; published `org.taoci.Glaze.Focus1` (external).
//!   `record`/critical still shown per policy (Ember separate).

use std::collections::BTreeMap;

/// Banner timeout, ms (no actions).
pub const BANNER_MS: u64 = 4000;
/// Banner timeout with actions, ms.
pub const BANNER_WITH_ACTIONS_MS: u64 = 8000;
/// Max banners visible at once.
pub const MAX_BANNER_VISIBLE: usize = 1;
/// Banner top inset, pt.
pub const BANNER_INSET_PX: f64 = 8.0;
/// Banner radius, pt.
pub const BANNER_RADIUS_PX: f64 = 22.0;
/// §11.2 card.
pub const CARD_W_PX: f64 = 358.0;
pub const CARD_H_PX: f64 = 80.0;
pub const CARD_X_PX: f64 = 16.0;
pub const ICON_PX: f64 = 32.0;
/// Stack offset step, pt (3 offset cards).
pub const STACK_STEP_PX: f64 = 8.0;
/// Cards shown in a group stack.
pub const STACK_MAX_CARDS: usize = 3;

/// `org.freedesktop.Notifications` urgency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Urgency {
    Low = 0,
    #[default]
    Normal = 1,
    /// Persistent banner.
    Critical = 2,
}

impl Urgency {
    pub fn from_hint(v: i64) -> Urgency {
        match v {
            0 => Urgency::Low,
            2 => Urgency::Critical,
            _ => Urgency::Normal,
        }
    }
}

/// One notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: u32,
    pub app_id: String,
    pub app_name: String,
    pub summary: String,
    pub body: String,
    pub icon: Option<String>,
    pub urgency: Urgency,
    /// Named actions (id, label).
    pub actions: Vec<(String, String)>,
    /// Supports inline reply.
    pub inline_reply: bool,
    /// Creation time (unix ms) for Today/Earlier.
    pub timestamp_ms: i64,
    /// Replaces id; coalesce.
    pub replaces_id: Option<u32>,
}

impl Notification {
    /// Banner timeout: persistent critical; 8 s with actions; 4 s else.
    pub fn banner_timeout_ms(&self) -> Option<u64> {
        if self.urgency == Urgency::Critical {
            None // persistent
        } else if !self.actions.is_empty() {
            Some(BANNER_WITH_ACTIONS_MS)
        } else {
            Some(BANNER_MS)
        }
    }

    /// App key for per-app grouping/coalescing.
    pub fn app_key(&self) -> &str {
        if self.app_id.is_empty() {
            &self.app_name
        } else {
            &self.app_id
        }
    }
}

/// Time section in the centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Today,
    Earlier,
}

/// `now_ms` (unix ms); `today_start_ms`. Today = `timestamp >= today_start`.
pub fn section(timestamp_ms: i64, today_start_ms: i64) -> Section {
    if timestamp_ms >= today_start_ms {
        Section::Today
    } else {
        Section::Earlier
    }
}

/// Per-app group in the centre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub app_key: String,
    pub app_name: String,
    /// Most recent first. Stack shows [`STACK_MAX_CARDS`] offset.
    pub notifications: Vec<Notification>,
    pub section: Section,
}

/// Focus mode (§3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusMode {
    #[default]
    Off,
    /// Do not disturb.
    DoNotDisturb,
    Sleep,
    Work,
}

impl FocusMode {
    pub const fn name(self) -> &'static str {
        match self {
            FocusMode::Off => "off",
            FocusMode::DoNotDisturb => "dnd",
            FocusMode::Sleep => "sleep",
            FocusMode::Work => "work",
        }
    }

    pub fn from_name(s: &str) -> FocusMode {
        match s {
            "dnd" | "do-not-disturb" => FocusMode::DoNotDisturb,
            "sleep" => FocusMode::Sleep,
            "work" => FocusMode::Work,
            _ => FocusMode::Off,
        }
    }
}

/// Focus policy. Published `org.taoci.Glaze.Focus1` (external).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Focus {
    pub mode: FocusMode,
    /// Per-app allow list (app keys that still notify).
    pub allow: Vec<String>,
    /// Schedule windows (start_min, end_min) minutes-since-midnight;
    /// empty = always. Applied by caller; model keeps data.
    pub schedule: Vec<(u16, u16)>,
}

impl Focus {
    /// Whether a notification should produce a banner/sound.
    /// `Critical` always; allow-listed always; focus mode suppresses
    /// others. `now_min` for schedule (caller).
    pub fn allows(&self, n: &Notification, now_min: u16) -> bool {
        if n.urgency == Urgency::Critical {
            return true;
        }
        if self.mode == FocusMode::Off {
            return true;
        }
        if !self.schedule.is_empty() && !self.in_schedule(now_min) {
            return true; // outside scheduled focus window
        }
        self.allow.iter().any(|a| a == n.app_key())
    }

    /// Inside any scheduled window `start <= now < end` (wrapping).
    pub fn in_schedule(&self, now_min: u16) -> bool {
        if self.schedule.is_empty() {
            return true;
        }
        self.schedule.iter().any(|&(s, e)| {
            if s <= e {
                now_min >= s && now_min < e
            } else {
                now_min >= s || now_min < e
            }
        })
    }
}

/// Notification store + banner queue + centre grouping.
#[derive(Debug, Clone, Default)]
pub struct Notifications {
    list: Vec<Notification>,
    next_id: u32,
}

impl Notifications {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list(&self) -> &[Notification] {
        &self.list
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Add or **coalesce per app**: a new notification for an app
    /// replaces its pending banner copy; `replaces_id` replaces that id.
    /// Returns assigned id.
    pub fn add(&mut self, mut n: Notification, coalesce: bool) -> u32 {
        if let Some(rid) = n.replaces_id {
            self.list.retain(|x| x.id != rid);
        }
        if n.id == 0 {
            self.next_id += 1;
            n.id = self.next_id;
        } else {
            self.next_id = self.next_id.max(n.id);
            self.list.retain(|x| x.id != n.id);
        }
        let id = n.id;
        // queue coalesces per app for the banner; store keeps history.
        let _ = coalesce;
        self.list.push(n);
        id
    }

    pub fn dismiss(&mut self, id: u32) -> bool {
        let before = self.list.len();
        self.list.retain(|n| n.id != id);
        self.list.len() != before
    }

    /// "Clear" per app group.
    pub fn clear_group(&mut self, app_key: &str) {
        self.list.retain(|n| n.app_key() != app_key);
    }

    pub fn clear_all(&mut self) {
        self.list.clear();
    }

    /// Highest-priority next banner: critical first, then oldest; one
    /// per app coalesced. `focus` filters.
    pub fn next_banner(&self, focus: &Focus, now_min: u16) -> Option<&Notification> {
        let mut candidates: Vec<&Notification> = self
            .list
            .iter()
            .filter(|n| focus.allows(n, now_min))
            .collect();
        // coalesce per app: keep most recent per app key
        let mut by_app: BTreeMap<&str, &Notification> = BTreeMap::new();
        for n in candidates.drain(..) {
            match by_app.get(n.app_key()) {
                Some(cur) if cur.timestamp_ms >= n.timestamp_ms => {}
                _ => {
                    by_app.insert(n.app_key(), n);
                }
            }
        }
        let mut v: Vec<&Notification> = by_app.into_values().collect();
        // critical first; then oldest
        v.sort_by(|a, b| {
            b.urgency
                .cmp(&a.urgency)
                .then(a.timestamp_ms.cmp(&b.timestamp_ms))
        });
        v.into_iter().next()
    }

    /// Grouped centre, Today then Earlier; groups by app; most recent
    /// first within; "Clear" per group.
    pub fn grouped(&self, today_start_ms: i64) -> Vec<Group> {
        let mut order: Vec<String> = Vec::new();
        let mut map: BTreeMap<String, Vec<Notification>> = BTreeMap::new();
        // most recent first overall
        let mut sorted = self.list.clone();
        sorted.sort_by(|a, b| b.timestamp_ms.cmp(&a.timestamp_ms));
        for n in sorted {
            let key = n.app_key().to_string();
            if !order.contains(&key) {
                order.push(key.clone());
            }
            map.entry(key).or_default().push(n);
        }
        let mut groups: Vec<Group> = order
            .into_iter()
            .map(|key| {
                let notes = map.remove(&key).unwrap_or_default();
                let app_name = notes
                    .first()
                    .map(|n| n.app_name.clone())
                    .unwrap_or_default();
                let sec = section(
                    notes.first().map(|n| n.timestamp_ms).unwrap_or(0),
                    today_start_ms,
                );
                Group {
                    app_key: key,
                    app_name,
                    notifications: notes,
                    section: sec,
                }
            })
            .collect();
        // Today groups first, then Earlier; recency within section
        groups.sort_by_key(|g| {
            (
                g.section == Section::Earlier,
                std::cmp::Reverse(g.notifications.first().map(|n| n.timestamp_ms).unwrap_or(0)),
            )
        });
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(id: u32, app: &str, ts: i64, urgency: Urgency, actions: usize) -> Notification {
        Notification {
            id,
            app_id: app.into(),
            app_name: app.into(),
            summary: "s".into(),
            body: "b".into(),
            icon: None,
            urgency,
            actions: (0..actions)
                .map(|i| (format!("a{i}"), format!("A{i}")))
                .collect(),
            inline_reply: false,
            timestamp_ms: ts,
            replaces_id: None,
        }
    }

    #[test]
    fn banner_timeouts() {
        assert_eq!(
            n(1, "a", 0, Urgency::Normal, 0).banner_timeout_ms(),
            Some(BANNER_MS)
        );
        assert_eq!(
            n(1, "a", 0, Urgency::Normal, 1).banner_timeout_ms(),
            Some(BANNER_WITH_ACTIONS_MS)
        );
        assert_eq!(n(1, "a", 0, Urgency::Critical, 0).banner_timeout_ms(), None); // persistent
        assert_eq!(BANNER_MS, 4000);
        assert_eq!(BANNER_WITH_ACTIONS_MS, 8000);
        assert_eq!(MAX_BANNER_VISIBLE, 1);
    }

    #[test]
    fn urgency_from_hint() {
        assert_eq!(Urgency::from_hint(0), Urgency::Low);
        assert_eq!(Urgency::from_hint(1), Urgency::Normal);
        assert_eq!(Urgency::from_hint(2), Urgency::Critical);
        assert_eq!(Urgency::from_hint(99), Urgency::Normal);
    }

    #[test]
    fn coalesce_per_app() {
        let mut s = Notifications::new();
        s.add(n(0, "a", 1, Urgency::Normal, 0), true);
        s.add(n(0, "a", 2, Urgency::Normal, 0), true);
        s.add(n(0, "b", 3, Urgency::Normal, 0), true);
        // store keeps history; banner coalesces per app → newest per app
        assert_eq!(s.len(), 3);
        let focus = Focus::default();
        let top = s.next_banner(&focus, 0).unwrap();
        // coalesced per app, FIFO (oldest first after critical): a@2 then b@3
        assert_eq!(top.app_key(), "a");
    }

    #[test]
    fn replaces_id() {
        let mut s = Notifications::new();
        let id = s.add(n(0, "a", 1, Urgency::Normal, 0), true);
        let mut n2 = n(id, "a", 2, Urgency::Normal, 0);
        n2.replaces_id = Some(id);
        s.add(n2, true);
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn critical_first_and_persistent() {
        let mut s = Notifications::new();
        s.add(n(0, "a", 1, Urgency::Normal, 0), true);
        s.add(n(0, "b", 5, Urgency::Critical, 0), true);
        let top = s.next_banner(&Focus::default(), 0).unwrap();
        assert_eq!(top.urgency, Urgency::Critical);
    }

    #[test]
    fn grouped_centre_today_earlier() {
        let mut s = Notifications::new();
        let day = 86_400_000i64;
        s.add(n(0, "a", 0, Urgency::Normal, 0), true); // earlier
        s.add(n(0, "a", day + 100, Urgency::Normal, 0), true); // today
        s.add(n(0, "b", day + 50, Urgency::Normal, 0), true); // today
        let groups = s.grouped(day); // today_start = start of today
        assert!(groups.iter().all(|g| !g.notifications.is_empty()));
        // Today groups first
        assert_eq!(groups[0].section, Section::Today);
        // group 'a' has both its notifications; clear per group works
        let a = groups.iter().find(|g| g.app_key == "a").unwrap();
        assert_eq!(a.notifications.len(), 2);
        s.clear_group("a");
        assert!(s.list().iter().all(|n| n.app_key() != "a"));
    }

    #[test]
    fn section_today_earlier() {
        assert_eq!(section(100, 50), Section::Today);
        assert_eq!(section(10, 50), Section::Earlier);
    }

    #[test]
    fn dismiss_clear() {
        let mut s = Notifications::new();
        let id = s.add(n(0, "a", 1, Urgency::Normal, 0), true);
        assert!(s.dismiss(id));
        assert!(s.is_empty());
        s.add(n(0, "a", 1, Urgency::Normal, 0), true);
        s.clear_all();
        assert!(s.is_empty());
    }

    #[test]
    fn focus_modes() {
        assert_eq!(FocusMode::default().name(), "off");
        assert_eq!(FocusMode::from_name("dnd"), FocusMode::DoNotDisturb);
        assert_eq!(FocusMode::from_name("sleep"), FocusMode::Sleep);
        assert_eq!(FocusMode::from_name("work"), FocusMode::Work);
        assert_eq!(FocusMode::from_name("x"), FocusMode::Off);
        let crit = n(1, "a", 0, Urgency::Critical, 0);
        let normal = n(2, "b", 0, Urgency::Normal, 0);
        // DND suppresses non-critical non-allowed
        let f = Focus {
            mode: FocusMode::DoNotDisturb,
            allow: vec![],
            schedule: vec![],
        };
        assert!(f.allows(&crit, 0));
        assert!(!f.allows(&normal, 0));
        // allow list
        let f = Focus {
            mode: FocusMode::DoNotDisturb,
            allow: vec!["b".into()],
            schedule: vec![],
        };
        assert!(f.allows(&normal, 0));
        // off allows all
        assert!(Focus::default().allows(&normal, 0));
    }

    #[test]
    fn schedule_wrapping() {
        let f = Focus {
            mode: FocusMode::DoNotDisturb,
            allow: vec![],
            schedule: vec![(22 * 60, 7 * 60)],
        };
        assert!(f.in_schedule(23 * 60)); // 23:00 night
        assert!(f.in_schedule(3 * 60)); // 03:00
        assert!(!f.in_schedule(12 * 60)); // noon
        // scheduled window inactive → notifications allowed
        let normal = n(1, "a", 0, Urgency::Normal, 0);
        assert!(f.allows(&normal, 12 * 60));
    }
}
