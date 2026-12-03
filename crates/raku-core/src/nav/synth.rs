//! Deterministic synthetic touch tracks (design §6.7 `glaze-touch::synth`;
//! portable reference; no wall clock, no randomness).
//!
//! GM3 acceptance: synthetic tracks `home`, `switcher`, `quick switch`
//! each recognised **20/20**. `docs/external/glaze-touch.md` keeps the
//! canonical external crate; this module is the in-repo reference used
//! to test [`super::homebar::HomeBar`].
//!
//! Track names (`bench/scenarios` `track` keys, external):
//! `home-fast`, `home-drag`, `switcher`, `quick-switch-right`,
//! `quick-switch-left`, `cancel`.

use super::Gesture;
use super::homebar::{
    Context, HOME_DY_FRAC, HOME_INDICATOR_BOTTOM_PX, HOME_INDICATOR_PILL_H_PX, HomeBar,
    HomeBarEvent, SWITCHER_DY_FRAC,
};

/// One synthetic event; `t_ms` monotonic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackEvent {
    pub t_ms: f64,
    pub x: f64,
    pub y: f64,
    pub kind: TrackEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackEventKind {
    Down,
    Move,
    Up,
}

/// A named deterministic track.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub name: &'static str,
    pub events: Vec<TrackEvent>,
    pub context: Context,
}

/// Sample spacing, ms.
pub const DT_MS: f64 = 8.0;

fn start(screen_w: f64, screen_h: f64) -> (f64, f64) {
    (
        screen_w / 2.0,
        screen_h - HOME_INDICATOR_BOTTOM_PX - HOME_INDICATOR_PILL_H_PX / 2.0,
    )
}

/// Up, release with `v_y < -800 pt/s`. Name `home-fast`.
pub fn home_fast(screen_w: f64, screen_h: f64) -> Track {
    let (x0, y0) = start(screen_w, screen_h);
    let speed = 1500.0;
    let dt = DT_MS / 1000.0;
    let step = speed * dt;
    let mut events = vec![TrackEvent {
        t_ms: 0.0,
        x: x0,
        y: y0,
        kind: TrackEventKind::Down,
    }];
    let mut t = 0.0;
    let mut y = y0;
    for _ in 0..12 {
        t += DT_MS;
        y -= step;
        events.push(TrackEvent {
            t_ms: t,
            x: x0,
            y,
            kind: TrackEventKind::Move,
        });
    }
    events.push(TrackEvent {
        t_ms: t,
        x: x0,
        y,
        kind: TrackEventKind::Up,
    });
    Track {
        name: "home-fast",
        events,
        context: Context::default(),
    }
}

/// Up `dy > 0.25 H`, release slowly, no pause → Home. Name `home-drag`.
pub fn home_drag(screen_w: f64, screen_h: f64) -> Track {
    let (x0, y0) = start(screen_w, screen_h);
    let dy_total = (HOME_DY_FRAC + 0.05) * screen_h;
    let speed = 250.0;
    let dt = DT_MS / 1000.0;
    let step = speed * dt;
    let target = y0 - dy_total;
    let mut events = vec![TrackEvent {
        t_ms: 0.0,
        x: x0,
        y: y0,
        kind: TrackEventKind::Down,
    }];
    let mut t = 0.0;
    let mut y = y0;
    while y - step > target {
        t += DT_MS;
        y -= step;
        events.push(TrackEvent {
            t_ms: t,
            x: x0,
            y,
            kind: TrackEventKind::Move,
        });
    }
    events.push(TrackEvent {
        t_ms: t,
        x: x0,
        y,
        kind: TrackEventKind::Up,
    });
    Track {
        name: "home-drag",
        events,
        context: Context::default(),
    }
}

/// Up `dy > 0.12 H`, then `|v| < 150` for `>= 120 ms`, release →
/// Switcher. Name `switcher`.
pub fn switcher(screen_w: f64, screen_h: f64) -> Track {
    let (x0, y0) = start(screen_w, screen_h);
    let dy_total = (SWITCHER_DY_FRAC + 0.03) * screen_h;
    let speed = 400.0;
    let dt = DT_MS / 1000.0;
    let step = speed * dt;
    let target = y0 - dy_total;
    let mut events = vec![TrackEvent {
        t_ms: 0.0,
        x: x0,
        y: y0,
        kind: TrackEventKind::Down,
    }];
    let mut t = 0.0;
    let mut y = y0;
    while y - step > target {
        t += DT_MS;
        y -= step;
        events.push(TrackEvent {
            t_ms: t,
            x: x0,
            y,
            kind: TrackEventKind::Move,
        });
    }
    // hold still 160 ms
    t += 160.0;
    events.push(TrackEvent {
        t_ms: t,
        x: x0,
        y,
        kind: TrackEventKind::Up,
    });
    Track {
        name: "switcher",
        events,
        context: Context::default(),
    }
}

/// Horizontal `dx = +70`, `|dx| > 2|dy|` → QuickSwitch(+1). Name
/// `quick-switch-right`.
pub fn quick_switch_right(screen_w: f64, screen_h: f64) -> Track {
    horizontal(screen_w, screen_h, 70.0, "quick-switch-right")
}

/// Horizontal `dx = -70` → QuickSwitch(-1). Name `quick-switch-left`.
pub fn quick_switch_left(screen_w: f64, screen_h: f64) -> Track {
    horizontal(screen_w, screen_h, -70.0, "quick-switch-left")
}

fn horizontal(screen_w: f64, screen_h: f64, dx_total: f64, name: &'static str) -> Track {
    let (x0, y0) = start(screen_w, screen_h);
    let speed = 600.0;
    let dt = DT_MS / 1000.0;
    let step = speed * dt;
    let target = x0 + dx_total;
    let mut events = vec![TrackEvent {
        t_ms: 0.0,
        x: x0,
        y: y0,
        kind: TrackEventKind::Down,
    }];
    let mut t = 0.0;
    let mut x = x0;
    if dx_total >= 0.0 {
        while x + step < target {
            t += DT_MS;
            x += step;
            events.push(TrackEvent {
                t_ms: t,
                x,
                y: y0,
                kind: TrackEventKind::Move,
            });
        }
    } else {
        while x - step > target {
            t += DT_MS;
            x -= step;
            events.push(TrackEvent {
                t_ms: t,
                x,
                y: y0,
                kind: TrackEventKind::Move,
            });
        }
    }
    events.push(TrackEvent {
        t_ms: t,
        x,
        y: y0,
        kind: TrackEventKind::Up,
    });
    Track {
        name,
        events,
        context: Context::default(),
    }
}

/// Small slow drag, release → cancel. Name `cancel`.
pub fn cancel(screen_w: f64, screen_h: f64) -> Track {
    let (x0, y0) = start(screen_w, screen_h);
    Track {
        name: "cancel",
        events: vec![
            TrackEvent {
                t_ms: 0.0,
                x: x0,
                y: y0,
                kind: TrackEventKind::Down,
            },
            TrackEvent {
                t_ms: 100.0,
                x: x0,
                y: y0 - 20.0,
                kind: TrackEventKind::Move,
            },
            TrackEvent {
                t_ms: 200.0,
                x: x0,
                y: y0 - 20.0,
                kind: TrackEventKind::Up,
            },
        ],
        context: Context::default(),
    }
}

/// Feed a track through a fresh [`HomeBar`]; return the release verdict.
pub fn recognize(track: &Track, screen_w: f64, screen_h: f64) -> Option<Gesture> {
    let mut bar = HomeBar::new(screen_w, screen_h);
    let mut verdict = None;
    for e in &track.events {
        let ev = match e.kind {
            TrackEventKind::Down => bar.on_down(e.t_ms, e.x, e.y, track.context),
            TrackEventKind::Move => bar.on_move(e.t_ms, e.x, e.y),
            TrackEventKind::Up => bar.on_up(e.t_ms, e.x, e.y),
        };
        if let HomeBarEvent::Released(r) = ev {
            verdict = r.gesture;
        }
    }
    verdict
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 390.0;
    const H: f64 = 844.0;
    const RUNS: usize = 20; // GM3: recognised 20/20

    fn recognised_20_of_20(track: &Track, want: Gesture) {
        for run in 0..RUNS {
            assert_eq!(recognize(track, W, H), Some(want), "run {run}");
        }
    }

    #[test]
    fn home_20_of_20() {
        recognised_20_of_20(&home_fast(W, H), Gesture::Home);
        recognised_20_of_20(&home_drag(W, H), Gesture::Home);
    }

    #[test]
    fn switcher_20_of_20() {
        recognised_20_of_20(&switcher(W, H), Gesture::Switcher);
    }

    #[test]
    fn quick_switch_20_of_20() {
        recognised_20_of_20(&quick_switch_right(W, H), Gesture::QuickSwitch(1));
        recognised_20_of_20(&quick_switch_left(W, H), Gesture::QuickSwitch(-1));
    }

    #[test]
    fn cancel_is_not_a_gesture() {
        assert_eq!(recognize(&cancel(W, H), W, H), None);
    }

    #[test]
    fn deterministic_identical_streams() {
        assert_eq!(home_fast(W, H), home_fast(W, H));
        assert_eq!(switcher(W, H), switcher(W, H));
        assert_eq!(quick_switch_right(W, H), quick_switch_right(W, H));
    }

    #[test]
    fn starts_in_band() {
        let t = home_fast(W, H);
        let first = t.events[0];
        assert_eq!(first.kind, TrackEventKind::Down);
        assert!(first.y >= H - super::super::homebar::EDGE_SWIPE_ZONE_PX);
    }
}
