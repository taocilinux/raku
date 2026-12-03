//! Clock app model: civil time, world clocks, stopwatch, timer, alarms.
//! All time is injected (monotonic ms or unix seconds); nothing here reads a
//! clock, so every rule is deterministic under test.

use std::path::Path;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- civil time

/// Broken-down time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// 0 = Monday ... 6 = Sunday.
    pub weekday: u32,
}

/// Unix seconds (UTC) plus `offset_min` to civil time (proleptic Gregorian).
pub fn civil(unix_secs: i64, offset_min: i32) -> Civil {
    let t = unix_secs + offset_min as i64 * 60;
    let days = t.div_euclid(86_400);
    let sod = t.rem_euclid(86_400) as u32;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    Civil {
        year: if m <= 2 { y + 1 } else { y },
        month: m,
        day: d,
        hour: sod / 3600,
        minute: sod % 3600 / 60,
        second: sod % 60,
        // 1970-01-01 was a Thursday (3).
        weekday: (days + 3).rem_euclid(7) as u32,
    }
}

pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// `HH:MM`.
pub fn hhmm(h: u32, m: u32) -> String {
    format!("{h:02}:{m:02}")
}

/// A world-clock city with a fixed standard-time UTC offset (no DST table:
/// shown as "standard time" so it is never silently wrong by an hour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct City {
    pub name: &'static str,
    pub offset_min: i32,
}

pub const CITIES: [City; 8] = [
    City {
        name: "UTC",
        offset_min: 0,
    },
    City {
        name: "Madrid (CET)",
        offset_min: 60,
    },
    City {
        name: "London (GMT)",
        offset_min: 0,
    },
    City {
        name: "New York (EST)",
        offset_min: -300,
    },
    City {
        name: "Los Angeles (PST)",
        offset_min: -480,
    },
    City {
        name: "Tokyo (JST)",
        offset_min: 540,
    },
    City {
        name: "Sydney (AEST)",
        offset_min: 600,
    },
    City {
        name: "Kolkata (IST)",
        offset_min: 330,
    },
];

// ----------------------------------------------------------------- stopwatch

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stopwatch {
    accumulated_ms: u64,
    started_at: Option<u64>,
    laps: Vec<u64>,
}

impl Stopwatch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn running(&self) -> bool {
        self.started_at.is_some()
    }

    pub fn elapsed_ms(&self, now: u64) -> u64 {
        self.accumulated_ms + self.started_at.map_or(0, |s| now.saturating_sub(s))
    }

    pub fn start(&mut self, now: u64) {
        if self.started_at.is_none() {
            self.started_at = Some(now);
        }
    }

    pub fn stop(&mut self, now: u64) {
        if let Some(s) = self.started_at.take() {
            self.accumulated_ms += now.saturating_sub(s);
        }
    }

    pub fn toggle(&mut self, now: u64) {
        if self.running() {
            self.stop(now)
        } else {
            self.start(now)
        }
    }

    /// Record a lap (only while running); returns its split time.
    pub fn lap(&mut self, now: u64) -> Option<u64> {
        if !self.running() {
            return None;
        }
        let total = self.elapsed_ms(now);
        let prev = self.laps.last().copied().unwrap_or(0);
        self.laps.push(total);
        Some(total - prev)
    }

    pub fn reset(&mut self) {
        *self = Stopwatch::default();
    }

    /// Cumulative lap marks.
    pub fn laps(&self) -> &[u64] {
        &self.laps
    }

    /// Split durations, oldest first.
    pub fn splits(&self) -> Vec<u64> {
        let mut prev = 0;
        self.laps
            .iter()
            .map(|t| {
                let d = t - prev;
                prev = *t;
                d
            })
            .collect()
    }
}

/// `MM:SS.cc` (or `H:MM:SS.cc` past an hour).
pub fn format_stopwatch(ms: u64) -> String {
    let cs = ms / 10 % 100;
    let s = ms / 1000 % 60;
    let m = ms / 60_000 % 60;
    let h = ms / 3_600_000;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{cs:02}")
    } else {
        format!("{m:02}:{s:02}.{cs:02}")
    }
}

// --------------------------------------------------------------------- timer

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerState {
    Idle,
    Running,
    Paused,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timer {
    duration_ms: u64,
    remaining_ms: u64,
    started_at: Option<u64>,
    finished: bool,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl Timer {
    pub fn new() -> Self {
        Timer {
            duration_ms: 0,
            remaining_ms: 0,
            started_at: None,
            finished: false,
        }
    }

    /// Set the duration (only when idle/finished). Max 99:59:59.
    pub fn set(&mut self, h: u32, m: u32, s: u32) {
        if self.state() == TimerState::Running || self.state() == TimerState::Paused {
            return;
        }
        let ms = ((h as u64 * 60 + m as u64) * 60 + s as u64) * 1000;
        self.duration_ms = ms.min(99 * 3_600_000 + 59 * 60_000 + 59_000);
        self.remaining_ms = self.duration_ms;
        self.finished = false;
    }

    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    pub fn start(&mut self, now: u64) {
        if self.remaining_ms == 0 || self.started_at.is_some() {
            return;
        }
        self.finished = false;
        self.started_at = Some(now);
    }

    pub fn pause(&mut self, now: u64) {
        if let Some(s) = self.started_at.take() {
            self.remaining_ms = self.remaining_ms.saturating_sub(now.saturating_sub(s));
            if self.remaining_ms == 0 {
                self.finished = true;
            }
        }
    }

    pub fn cancel(&mut self) {
        self.started_at = None;
        self.remaining_ms = self.duration_ms;
        self.finished = false;
    }

    pub fn remaining_ms(&self, now: u64) -> u64 {
        match self.started_at {
            Some(s) => self.remaining_ms.saturating_sub(now.saturating_sub(s)),
            None => self.remaining_ms,
        }
    }

    /// Advance; returns true exactly once when the timer reaches zero.
    pub fn poll(&mut self, now: u64) -> bool {
        if self.started_at.is_some() && self.remaining_ms(now) == 0 {
            self.started_at = None;
            self.remaining_ms = 0;
            self.finished = true;
            return true;
        }
        false
    }

    pub fn state(&self) -> TimerState {
        if self.finished {
            TimerState::Finished
        } else if self.started_at.is_some() {
            TimerState::Running
        } else if self.remaining_ms > 0 && self.remaining_ms < self.duration_ms {
            TimerState::Paused
        } else {
            TimerState::Idle
        }
    }
}

/// `H:MM:SS` or `MM:SS`, rounding up so 0:00 only shows when done.
pub fn format_timer(ms: u64) -> String {
    let total = ms.div_ceil(1000);
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

// -------------------------------------------------------------------- alarms

/// Weekday mask bits: bit 0 = Monday ... bit 6 = Sunday. 0 = one-shot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alarm {
    pub id: u32,
    pub label: String,
    pub hour: u32,
    pub minute: u32,
    #[serde(default)]
    pub days: u8,
    pub enabled: bool,
}

impl Alarm {
    pub fn repeat_text(&self) -> String {
        match self.days {
            0 => "Once".into(),
            0b0111_1111 => "Every day".into(),
            0b0001_1111 => "Weekdays".into(),
            0b0110_0000 => "Weekends".into(),
            d => (0..7)
                .filter(|i| d & (1 << i) != 0)
                .map(|i| WEEKDAYS[i as usize])
                .collect::<Vec<_>>()
                .join(" "),
        }
    }

    /// Minutes from `now` until this alarm next fires (strictly in the
    /// future within the minute resolution: an alarm at the current minute is
    /// "now" = 0 only when `include_now`).
    pub fn minutes_until(&self, now: &Civil, include_now: bool) -> Option<u32> {
        if !self.enabled {
            return None;
        }
        let now_min = now.hour * 60 + now.minute;
        let at = self.hour * 60 + self.minute;
        for add_days in 0..8u32 {
            let wd = (now.weekday + add_days) % 7;
            if self.days != 0 && self.days & (1 << wd) == 0 {
                continue;
            }
            let delta = (add_days * 1440 + at) as i64 - now_min as i64;
            if delta > 0 || (delta == 0 && include_now) {
                return Some(delta as u32);
            }
        }
        None
    }
}

/// Text such as "in 7h 05m".
pub fn until_text(minutes: u32) -> String {
    let (d, h, m) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    if d > 0 {
        format!("in {d}d {h}h")
    } else if h > 0 {
        format!("in {h}h {m:02}m")
    } else {
        format!("in {m}m")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlarmStore {
    pub alarms: Vec<Alarm>,
    #[serde(default)]
    next_id: u32,
    /// Last minute (unix minutes) already evaluated, so a minute never rings
    /// twice. Not persisted.
    #[serde(skip)]
    last_checked_min: Option<i64>,
}

impl AlarmStore {
    pub fn load(path: &Path) -> Self {
        crate::store::load_json(path).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::save_json(path, self)
    }

    pub fn add(&mut self, hour: u32, minute: u32, days: u8, label: &str) -> u32 {
        self.next_id = self
            .next_id
            .max(self.alarms.iter().map(|a| a.id).max().unwrap_or(0))
            + 1;
        let id = self.next_id;
        self.alarms.push(Alarm {
            id,
            label: label.trim().to_string(),
            hour: hour.min(23),
            minute: minute.min(59),
            days: days & 0x7f,
            enabled: true,
        });
        self.alarms.sort_by_key(|a| (a.hour, a.minute, a.id));
        id
    }

    pub fn remove(&mut self, id: u32) {
        self.alarms.retain(|a| a.id != id);
    }

    pub fn set_enabled(&mut self, id: u32, on: bool) {
        if let Some(a) = self.alarms.iter_mut().find(|a| a.id == id) {
            a.enabled = on;
        }
    }

    /// Soonest enabled alarm.
    pub fn next(&self, now: &Civil) -> Option<(&Alarm, u32)> {
        self.alarms
            .iter()
            .filter_map(|a| a.minutes_until(now, false).map(|m| (a, m)))
            .min_by_key(|(_, m)| *m)
    }

    /// Alarms ringing at `now` (call about once a second). One-shot alarms
    /// disable themselves. Each wall-clock minute rings at most once.
    pub fn poll(&mut self, unix_secs: i64, offset_min: i32) -> Vec<Alarm> {
        let minute = unix_secs.div_euclid(60);
        if self.last_checked_min == Some(minute) {
            return Vec::new();
        }
        self.last_checked_min = Some(minute);
        let now = civil(unix_secs, offset_min);
        let mut rung = Vec::new();
        for a in self.alarms.iter_mut().filter(|a| a.enabled) {
            let day_ok = a.days == 0 || a.days & (1 << now.weekday) != 0;
            if day_ok && a.hour == now.hour && a.minute == now.minute {
                rung.push(a.clone());
                if a.days == 0 {
                    a.enabled = false;
                }
            }
        }
        rung
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2024-03-15 (Friday) 08:30:00 UTC
    const T: i64 = 1_710_491_400;

    #[test]
    fn civil_time() {
        let c = civil(T, 0);
        assert_eq!(
            (c.year, c.month, c.day, c.hour, c.minute),
            (2024, 3, 15, 8, 30)
        );
        assert_eq!(c.weekday, 4);
        let tokyo = civil(T, 540);
        assert_eq!((tokyo.hour, tokyo.minute), (17, 30));
        let e = civil(0, 0);
        assert_eq!((e.year, e.month, e.day, e.weekday), (1970, 1, 1, 3));
        let leap = civil(1_709_164_800, 0); // 2024-02-29
        assert_eq!((leap.month, leap.day), (2, 29));
        let neg = civil(-1, 0);
        assert_eq!(
            (neg.year, neg.month, neg.day, neg.second),
            (1969, 12, 31, 59)
        );
    }

    #[test]
    fn stopwatch_flow() {
        let mut s = Stopwatch::new();
        assert_eq!(s.lap(0), None);
        s.start(1000);
        assert_eq!(s.elapsed_ms(1500), 500);
        assert_eq!(s.lap(2000), Some(1000));
        assert_eq!(s.lap(3500), Some(1500));
        s.stop(4000);
        assert_eq!(s.elapsed_ms(9999), 3000);
        s.start(10_000);
        assert_eq!(s.elapsed_ms(10_500), 3500);
        assert_eq!(s.splits(), vec![1000, 1500]);
        s.reset();
        assert_eq!(s.elapsed_ms(20_000), 0);
        assert_eq!(format_stopwatch(61_230), "01:01.23");
        assert_eq!(format_stopwatch(3_661_000), "1:01:01.00");
    }

    #[test]
    fn timer_flow() {
        let mut t = Timer::new();
        t.start(0);
        assert_eq!(t.state(), TimerState::Idle);
        t.set(0, 1, 0);
        t.start(100);
        assert_eq!(t.state(), TimerState::Running);
        assert_eq!(t.remaining_ms(10_100), 50_000);
        t.pause(10_100);
        assert_eq!(t.state(), TimerState::Paused);
        t.set(1, 0, 0); // ignored while paused
        assert_eq!(t.duration_ms(), 60_000);
        t.start(20_000);
        assert!(!t.poll(60_000));
        assert!(t.poll(70_001));
        assert!(!t.poll(80_000));
        assert_eq!(t.state(), TimerState::Finished);
        t.cancel();
        assert_eq!(t.remaining_ms(0), 60_000);
        assert_eq!(format_timer(59_001), "01:00");
        assert_eq!(format_timer(3_600_000), "1:00:00");
    }

    #[test]
    fn alarm_scheduling() {
        let now = civil(T, 0); // Fri 08:30
        let mut a = Alarm {
            id: 1,
            label: String::new(),
            hour: 7,
            minute: 0,
            days: 0,
            enabled: true,
        };
        assert_eq!(a.minutes_until(&now, false), Some(22 * 60 + 30));
        a.days = 0b0000_0001; // Mondays only
        assert_eq!(
            a.minutes_until(&now, false),
            Some(3 * 1440 + 7 * 60 - (8 * 60 + 30))
        );
        a.days = 0b0001_0000; // Fridays: same minute excluded, next week
        a.hour = 8;
        a.minute = 30;
        assert_eq!(a.minutes_until(&now, false), Some(7 * 1440));
        assert_eq!(a.minutes_until(&now, true), Some(0));
        a.enabled = false;
        assert_eq!(a.minutes_until(&now, true), None);
        assert_eq!(until_text(425), "in 7h 05m");
    }

    #[test]
    fn alarm_poll_rings_once_and_disables_oneshot() {
        let mut s = AlarmStore::default();
        let once = s.add(8, 30, 0, "wake");
        let daily = s.add(8, 30, 0b0111_1111, "daily");
        let rung = s.poll(T, 0);
        assert_eq!(rung.len(), 2);
        assert!(s.poll(T + 5, 0).is_empty());
        assert!(!s.alarms.iter().find(|a| a.id == once).unwrap().enabled);
        assert!(s.alarms.iter().find(|a| a.id == daily).unwrap().enabled);
        assert!(s.poll(T + 86_400, 0).len() == 1);
    }

    #[test]
    fn alarm_store_persists() {
        let dir = crate::store::temp_dir("alarms");
        let p = dir.join("alarms.json");
        let mut s = AlarmStore::default();
        s.add(6, 45, 0b0001_1111, " gym ");
        s.add(9, 0, 0, "");
        s.save(&p).unwrap();
        let l = AlarmStore::load(&p);
        assert_eq!(l.alarms.len(), 2);
        assert_eq!(l.alarms[0].label, "gym");
        assert_eq!(l.alarms[0].repeat_text(), "Weekdays");
        let mut l = l;
        assert_eq!(l.add(1, 0, 0, ""), 3);
    }
}
