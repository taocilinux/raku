//! Home-bar recogniser (design §4.1).
//!
//! Pure state machine over timestamped touch samples in logical pt. A
//! touch starting inside the **bottom edge band** ([`EDGE_SWIPE_ZONE_PX`],
//! `EDGE_SWIPE_ZONE_PX = 24`, `EDGE_SWIPE_ZONE_PX` alias of
//! [`super::EDGE`]; the home-indicator band itself is
//! [`HOME_BAR_BAND_PX`] = 34) is **consumed**; everything else is ignored.
//! While the finger is down every value tracks the finger **1:1**; only
//! the release is spring-animated ([`CANCEL_SPRING`] on cancel).
//!
//! Recognition (release decisions returned, not acted; §4.1):
//!
//! - **Home**: up, release `v_y < -800 pt/s`, or `dy > 0.25 H` and
//!   `v_y < 300 pt/s`;
//! - **Switcher**: up, `dy > 0.12 H`, then `|v| < 150 pt/s` for `120 ms`
//!   (the pause). A paused release at `dy > 0.25 H` reads as Switcher:
//!   pausing *is* the discriminator, the table lists Home first;
//! - **Quick switch**: horizontal along the bar, `|dx| > 40` and
//!   `|dx| > 2|dy|` → `+1` towards older apps (drag right) / `-1`;
//! - **Cancel**: any other release → spring back (`0.32, 1.0`).
//!
//! From home: up from the bar on home is a no-op with
//! [`FROM_HOME_RUBBER_PX`] rubber; up again from Shelf → page 1
//! (shell-side; `Context::from_shelf` is reported).
//!
//! Velocity = least-squares slope per axis over the trailing
//! [`VELOCITY_WINDOW_MS`] = 100 ms ([`motion::estimate_velocity`],
//! §5.1); `|v| < 150` sustained `>= 120 ms` drives the pause; samples
//! while holding still count. Portable; compositor emission
//! (`glaze-touch`, `glaze_shell_v1.gesture`) is external
//! (`docs/external/gm3-navigation.md`).

use std::collections::VecDeque;

use super::Gesture;
use crate::motion::{self, SpringParams};

/// Gesture band from the bottom edge, pt (`EDGE_SWIPE_ZONE_PX`, §4.1).
pub const EDGE_SWIPE_ZONE_PX: f64 = 24.0;
/// Home-indicator band height, pt (§11.2/§11.4).
pub const HOME_BAR_BAND_PX: f64 = 34.0;
/// Home indicator pill width, pt (§11.2).
pub const HOME_INDICATOR_PILL_W_PX: f64 = 134.0;
/// Home indicator pill height, pt (§11.2).
pub const HOME_INDICATOR_PILL_H_PX: f64 = 5.0;
/// Home indicator distance from bottom, pt (§11.2).
pub const HOME_INDICATOR_BOTTOM_PX: f64 = 8.0;

/// Home: release `v_y` strictly below this, pt/s (§4.1).
pub const HOME_RELEASE_VY_PT_S: f64 = -800.0;
/// Home: `dy > 0.25 H` fraction (§4.1).
pub const HOME_DY_FRAC: f64 = 0.25;
/// Home: `v_y < 300 pt/s` bound for the dy rule (§4.1).
pub const HOME_DY_VY_MAX_PT_S: f64 = 300.0;
/// Switcher: `dy > 0.12 H` fraction (§4.1).
pub const SWITCHER_DY_FRAC: f64 = 0.12;
/// Switcher pause speed bound `|v| < 150 pt/s` (§4.1).
pub const SWITCHER_PAUSE_VY_PT_S: f64 = 150.0;
/// Switcher pause duration, ms (§4.1).
pub const SWITCHER_PAUSE_MS: f64 = 120.0;
/// Quick switch: `|dx| > 40 pt` (§4.1).
pub const QUICK_SWITCH_DX_PX: f64 = 40.0;
/// Quick switch: `|dx| > 2|dy|` (§4.1).
pub const QUICK_SWITCH_DX_FACTOR: f64 = 2.0;
/// Cancel spring back `(0.32, 1.0)` (§4.1).
pub const CANCEL_SPRING: SpringParams = SpringParams::new(0.32, 1.0);
/// From home, up from the bar on home: no-op rubber, pt (§4.1).
pub const FROM_HOME_RUBBER_PX: f64 = 8.0;
/// Velocity least-squares trailing window, ms (§5.1).
pub const VELOCITY_WINDOW_MS: f64 = 100.0;
/// Hold duration counted towards the pause while no events arrive, ms.
pub const PAUSE_IDLE_MS: f64 = SWITCHER_PAUSE_MS;

/// Shell context at touch-down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Context {
    /// Shell is on home (no app). From home, home-bar-up is a no-op
    /// rubber; nothing is intercepted from an app.
    pub from_home: bool,
    /// Shell is on the trailing Shelf page; up again from Shelf → page 1
    /// (shell applies; recogniser reports it).
    pub from_shelf: bool,
}

/// One touch sample, logical pt; `t_ms` monotonic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub t_ms: f64,
    pub x: f64,
    pub y: f64,
}

/// 1:1 progress while the finger is down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    /// Finger delta from down, pt.
    pub dx: f64,
    /// Upward travel (start.y − y), pt; negative = dragged down.
    pub dy: f64,
    /// Home-pull fraction `dy / (0.25 H)` clamped to `0..=1`.
    pub progress: f64,
    /// Least-squares velocity, pt/s.
    pub vx: f64,
    pub vy: f64,
    pub speed: f64,
    /// Pause: `|v| < 150` sustained `>= 120 ms` while `dy > 0.12 H`.
    pub paused: bool,
    /// Current quick-switch candidate `+1`/`-1`/`0`.
    pub quick_switch: i32,
    /// Rubber displacement applied from home, pt (cap
    /// [`FROM_HOME_RUBBER_PX`]).
    pub rubber_px: f64,
}

/// Release decision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Release {
    /// Recognised gesture; `None` = cancel → spring back.
    pub gesture: Option<Gesture>,
    pub dx: f64,
    pub dy: f64,
    pub vx: f64,
    pub vy: f64,
    pub speed: f64,
    /// Home-pull fraction at release.
    pub progress: f64,
    /// Pause held at release.
    pub paused: bool,
    /// Spring for cancel / spring-back ([`CANCEL_SPRING`]).
    pub cancel_spring: SpringParams,
    pub from_home: bool,
    pub from_shelf: bool,
    /// Rubber applied from home, pt.
    pub rubber_px: f64,
}

/// Recogniser output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HomeBarEvent {
    /// Finger down inside the consumed bottom band.
    Began {
        start: Sample,
        from_home: bool,
        from_shelf: bool,
    },
    Progress(Progress),
    Released(Release),
    /// Not tracking (started outside band / no tracking).
    Ignored,
}

/// Portable home-bar recogniser. `screen` in pt; samples in pt.
#[derive(Debug, Clone)]
pub struct HomeBar {
    screen_w: f64,
    screen_h: f64,
    tracking: bool,
    start: Sample,
    last: Sample,
    samples: VecDeque<Sample>,
    /// Continuous sub-threshold-speed run while `dy > 0.12 H`, ms.
    low_run_ms: f64,
    /// Time of last move event, ms.
    last_move_ms: f64,
    from_home: bool,
    from_shelf: bool,
}

impl HomeBar {
    pub fn new(screen_w: f64, screen_h: f64) -> Self {
        Self {
            screen_w,
            screen_h,
            tracking: false,
            start: Sample {
                t_ms: 0.0,
                x: 0.0,
                y: 0.0,
            },
            last: Sample {
                t_ms: 0.0,
                x: 0.0,
                y: 0.0,
            },
            samples: VecDeque::new(),
            low_run_ms: 0.0,
            last_move_ms: 0.0,
            from_home: false,
            from_shelf: false,
        }
    }

    pub fn screen(&self) -> (f64, f64) {
        (self.screen_w, self.screen_h)
    }

    pub fn set_screen(&mut self, w: f64, h: f64) {
        self.screen_w = w;
        self.screen_h = h;
    }

    pub fn is_tracking(&self) -> bool {
        self.tracking
    }

    /// Bottom-edge band hit test: `y >= H - EDGE_SWIPE_ZONE_PX`,
    /// `x` inside `[0, W]`, `y <= H` (+ one band for overscroll).
    pub fn in_band(&self, x: f64, y: f64) -> bool {
        x >= 0.0
            && x <= self.screen_w
            && y >= self.screen_h - EDGE_SWIPE_ZONE_PX
            && y <= self.screen_h + EDGE_SWIPE_ZONE_PX
    }

    /// Touch down. Consumes (`Began`) only inside the bottom band.
    pub fn on_down(&mut self, t_ms: f64, x: f64, y: f64, ctx: Context) -> HomeBarEvent {
        if !self.in_band(x, y) {
            self.tracking = false;
            return HomeBarEvent::Ignored;
        }
        let s = Sample { t_ms, x, y };
        self.tracking = true;
        self.start = s;
        self.last = s;
        self.samples.clear();
        self.samples.push_back(s);
        self.low_run_ms = 0.0;
        self.last_move_ms = t_ms;
        self.from_home = ctx.from_home;
        self.from_shelf = ctx.from_shelf;
        HomeBarEvent::Began {
            start: s,
            from_home: self.from_home,
            from_shelf: self.from_shelf,
        }
    }

    /// Touch move. 1:1 progress; no spring while down.
    pub fn on_move(&mut self, t_ms: f64, x: f64, y: f64) -> HomeBarEvent {
        if !self.tracking {
            return HomeBarEvent::Ignored;
        }
        let prev_move = self.last_move_ms;
        self.push(t_ms, x, y);
        let (vx, vy, speed) = self.velocity_at(t_ms, (x, y));
        let dy = self.start.y - y;
        let dy_frac = dy / self.screen_h.max(1.0);
        // sustained sub-threshold run (events + idle handled at release)
        let dt = (t_ms - prev_move).max(0.0);
        if speed < SWITCHER_PAUSE_VY_PT_S && dy_frac > SWITCHER_DY_FRAC {
            self.low_run_ms += dt;
        } else {
            self.low_run_ms = 0.0;
        }
        self.last_move_ms = t_ms;
        HomeBarEvent::Progress(self.progress(t_ms, x, y, vx, vy, speed))
    }

    /// Touch up. Release decision returned, not acted.
    pub fn on_up(&mut self, t_ms: f64, x: f64, y: f64) -> HomeBarEvent {
        if !self.tracking {
            return HomeBarEvent::Ignored;
        }
        let (vx, vy, speed) = self.velocity_at(t_ms, (x, y));
        let dx = x - self.start.x;
        let dy = self.start.y - y;
        let h = self.screen_h.max(1.0);
        let dy_frac = dy / h;
        let idle = (t_ms - self.last_move_ms).max(0.0);
        let paused = dy_frac > SWITCHER_DY_FRAC
            && speed < SWITCHER_PAUSE_VY_PT_S
            && self.low_run_ms + idle >= SWITCHER_PAUSE_MS;
        let qs = quick_switch(dx, dy);
        let gesture = if qs != 0 {
            Some(Gesture::QuickSwitch(qs))
        } else if vy < HOME_RELEASE_VY_PT_S {
            Some(Gesture::Home)
        } else if paused {
            Some(Gesture::Switcher)
        } else if dy_frac > HOME_DY_FRAC && vy < HOME_DY_VY_MAX_PT_S {
            Some(Gesture::Home)
        } else {
            None
        };
        self.tracking = false;
        let rubber_px = self.rubber_px(dy);
        HomeBarEvent::Released(Release {
            gesture,
            dx,
            dy,
            vx,
            vy,
            speed,
            progress: (dy_frac / HOME_DY_FRAC).clamp(0.0, 1.0),
            paused,
            cancel_spring: CANCEL_SPRING,
            from_home: self.from_home,
            from_shelf: self.from_shelf,
            rubber_px,
        })
    }

    /// Touch cancelled (compositor): spring back, no gesture.
    pub fn on_cancel(&mut self) -> HomeBarEvent {
        self.tracking = false;
        HomeBarEvent::Ignored
    }

    fn rubber_px(&self, dy: f64) -> f64 {
        if self.from_home {
            dy.clamp(0.0, FROM_HOME_RUBBER_PX)
        } else {
            0.0
        }
    }

    fn push(&mut self, t_ms: f64, x: f64, y: f64) {
        self.samples.push_back(Sample { t_ms, x, y });
        self.last = Sample { t_ms, x, y };
        // keep twice the window; prune older
        let cutoff = t_ms - 2.0 * VELOCITY_WINDOW_MS;
        while self.samples.len() > 2
            && self
                .samples
                .front()
                .map(|s| s.t_ms < cutoff)
                .unwrap_or(false)
        {
            self.samples.pop_front();
        }
    }

    /// `(vx, vy, speed)` pt/s at `t_now`, LSQ over trailing
    /// [`VELOCITY_WINDOW_MS`] including a synthetic current sample.
    pub fn velocity_at(&self, t_now: f64, pos: (f64, f64)) -> (f64, f64, f64) {
        let cutoff = t_now - VELOCITY_WINDOW_MS;
        let mut xs: Vec<(f64, f64)> = Vec::new();
        let mut ys: Vec<(f64, f64)> = Vec::new();
        for s in &self.samples {
            if s.t_ms >= cutoff && s.t_ms <= t_now {
                xs.push((s.t_ms, s.x));
                ys.push((s.t_ms, s.y));
            }
        }
        xs.push((t_now, pos.0));
        ys.push((t_now, pos.1));
        let vx = motion::estimate_velocity(&xs, VELOCITY_WINDOW_MS);
        let vy = motion::estimate_velocity(&ys, VELOCITY_WINDOW_MS);
        // estimate_velocity returns pt/ms; report pt/s
        let vx_s = vx * 1000.0;
        let vy_s = vy * 1000.0;
        (vx_s, vy_s, vx_s.hypot(vy_s))
    }

    fn progress(&self, t_ms: f64, x: f64, y: f64, vx: f64, vy: f64, speed: f64) -> Progress {
        let h = self.screen_h.max(1.0);
        let dx = x - self.start.x;
        let dy = self.start.y - y;
        let dy_frac = dy / h;
        let idle = (t_ms - self.last_move_ms).max(0.0);
        let paused = dy_frac > SWITCHER_DY_FRAC
            && speed < SWITCHER_PAUSE_VY_PT_S
            && self.low_run_ms + idle >= SWITCHER_PAUSE_MS;
        Progress {
            dx,
            dy,
            progress: (dy_frac / HOME_DY_FRAC).clamp(0.0, 1.0),
            vx,
            vy,
            speed,
            paused,
            quick_switch: quick_switch(dx, dy),
            rubber_px: self.rubber_px(dy),
        }
    }
}

/// Quick-switch test `|dx| > 40` and `|dx| > 2|dy|` (§4.1). `+1` drag
/// right (towards older apps; cards slide with finger), `-1` drag left.
pub fn quick_switch(dx: f64, dy: f64) -> i32 {
    if dx.abs() > QUICK_SWITCH_DX_PX && dx.abs() > QUICK_SWITCH_DX_FACTOR * dy.abs() {
        if dx > 0.0 { 1 } else { -1 }
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 390.0;
    const H: f64 = 844.0;

    fn bar() -> HomeBar {
        HomeBar::new(W, H)
    }

    #[test]
    fn band_consumes_bottom_edge_only() {
        let mut b = bar();
        assert!(matches!(
            b.on_down(0.0, W / 2.0, H - 4.0, Context::default()),
            HomeBarEvent::Began { .. }
        ));
        assert!(b.is_tracking());
        assert!(!matches!(
            b.on_up(50.0, W / 2.0, H - 4.0,),
            HomeBarEvent::Ignored
        ));
        // start above band → ignored
        let mut b = bar();
        assert!(matches!(
            b.on_down(0.0, W / 2.0, H - 100.0, Context::default()),
            HomeBarEvent::Ignored
        ));
        assert!(matches!(
            b.on_move(8.0, W / 2.0, H - 200.0),
            HomeBarEvent::Ignored
        ));
        assert!(matches!(
            b.on_up(16.0, W / 2.0, H - 200.0),
            HomeBarEvent::Ignored
        ));
        // band edge
        assert!(b.in_band(10.0, H - EDGE_SWIPE_ZONE_PX));
        assert!(!b.in_band(10.0, H - EDGE_SWIPE_ZONE_PX - 1.0));
    }

    #[test]
    fn fast_up_is_home() {
        let mut b = bar();
        b.on_down(0.0, W / 2.0, H - 8.0, Context::default());
        let mut t = 0.0;
        let mut y = H - 8.0;
        for _ in 0..12 {
            t += 8.0;
            y -= 12.0; // 1500 pt/s up
            b.on_move(t, W / 2.0, y);
        }
        match b.on_up(t, W / 2.0, y) {
            HomeBarEvent::Released(r) => {
                assert_eq!(r.gesture, Some(Gesture::Home));
                assert!(r.vy < HOME_RELEASE_VY_PT_S);
                assert!(!r.paused);
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn far_slow_drag_is_home_when_not_paused() {
        let mut b = bar();
        b.on_down(0.0, W / 2.0, H - 8.0, Context::default());
        let dy_total = 0.30 * H;
        let speed = 250.0; // pt/s up
        let dt = 8.0;
        let step = speed * dt / 1000.0;
        let mut t = 0.0;
        let mut y = H - 8.0;
        let target = y - dy_total;
        while y - step > target {
            t += dt;
            y -= step;
            b.on_move(t, W / 2.0, y);
        }
        match b.on_up(t, W / 2.0, y) {
            HomeBarEvent::Released(r) => {
                assert_eq!(r.gesture, Some(Gesture::Home), "{r:?}");
                assert!(r.dy > 0.25 * H);
                assert!(r.vy < HOME_DY_VY_MAX_PT_S && r.vy > HOME_RELEASE_VY_PT_S);
                assert!(!r.paused);
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn pause_is_switcher() {
        let mut b = bar();
        b.on_down(0.0, W / 2.0, H - 8.0, Context::default());
        let dy_total = 0.15 * H;
        let speed = 400.0;
        let dt = 8.0;
        let step = speed * dt / 1000.0;
        let mut t = 0.0;
        let mut y = H - 8.0;
        let target = y - dy_total;
        while y - step > target {
            t += dt;
            y -= step;
            b.on_move(t, W / 2.0, y);
        }
        // hold still 160 ms
        t += 160.0;
        match b.on_up(t, W / 2.0, y) {
            HomeBarEvent::Released(r) => {
                assert_eq!(r.gesture, Some(Gesture::Switcher), "{r:?}");
                assert!(r.paused);
                assert!(r.dy > SWITCHER_DY_FRAC * H && r.dy < HOME_DY_FRAC * H);
                assert!(r.speed < SWITCHER_PAUSE_VY_PT_S);
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn horizontal_is_quick_switch() {
        for (dx, dir) in [(70.0_f64, 1), (-70.0_f64, -1)] {
            let mut b = bar();
            let x0 = W / 2.0;
            b.on_down(0.0, x0, H - 8.0, Context::default());
            let mut t = 0.0;
            let mut x = x0;
            let step = 600.0 * 8.0 / 1000.0;
            while (x - x0).abs() < dx.abs() {
                t += 8.0;
                x += if dx > 0.0 { step } else { -step };
                b.on_move(t, x, H - 8.0);
            }
            match b.on_up(t, x, H - 8.0) {
                HomeBarEvent::Released(r) => {
                    assert_eq!(r.gesture, Some(Gesture::QuickSwitch(dir)), "{r:?}")
                }
                e => panic!("{e:?}"),
            }
        }
        assert_eq!(quick_switch(41.0, 1.0), 1);
        assert_eq!(quick_switch(-41.0, 1.0), -1);
        assert_eq!(quick_switch(40.0, 0.0), 0); // strictly >
        assert_eq!(quick_switch(50.0, 30.0), 0); // |dx| !> 2|dy|
    }

    #[test]
    fn cancel_springs_back() {
        let mut b = bar();
        b.on_down(0.0, W / 2.0, H - 8.0, Context::default());
        // small, slow drag then release (not a fast flick, not a pause)
        b.on_move(100.0, W / 2.0, H - 8.0 - 20.0);
        match b.on_up(200.0, W / 2.0, H - 8.0 - 20.0) {
            HomeBarEvent::Released(r) => {
                assert_eq!(r.gesture, None);
                assert_eq!(r.cancel_spring, CANCEL_SPRING);
                assert_eq!(r.cancel_spring, SpringParams::new(0.32, 1.0));
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn progress_is_one_to_one_and_clamped() {
        let mut b = bar();
        b.on_down(0.0, W / 2.0, H - 8.0, Context::default());
        match b.on_move(8.0, W / 2.0, H - 8.0 - 0.125 * H) {
            HomeBarEvent::Progress(p) => {
                assert!((p.dy - 0.125 * H).abs() < 1e-9);
                assert!((p.progress - 0.5).abs() < 1e-9); // 0.125H / 0.25H
                assert_eq!(p.dx, 0.0);
            }
            e => panic!("{e:?}"),
        }
        match b.on_move(16.0, W / 2.0, -1000.0) {
            HomeBarEvent::Progress(p) => assert_eq!(p.progress, 1.0),
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn from_home_rubber_cap() {
        let mut b = bar();
        b.on_down(
            0.0,
            W / 2.0,
            H - 8.0,
            Context {
                from_home: true,
                from_shelf: false,
            },
        );
        match b.on_move(8.0, W / 2.0, H - 8.0 - 50.0) {
            HomeBarEvent::Progress(p) => assert_eq!(p.rubber_px, FROM_HOME_RUBBER_PX),
            e => panic!("{e:?}"),
        }
        match b.on_up(16.0, W / 2.0, H - 8.0 - 50.0) {
            HomeBarEvent::Released(r) => {
                assert!(r.from_home);
                assert_eq!(r.rubber_px, FROM_HOME_RUBBER_PX);
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn from_shelf_reported() {
        let mut b = bar();
        b.on_down(
            0.0,
            W / 2.0,
            H - 8.0,
            Context {
                from_home: true,
                from_shelf: true,
            },
        );
        match b.on_up(100.0, W / 2.0, H - 8.0) {
            HomeBarEvent::Released(r) => assert!(r.from_shelf),
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn constants_match_design() {
        assert_eq!(EDGE_SWIPE_ZONE_PX, 24.0);
        assert_eq!(HOME_BAR_BAND_PX, 34.0);
        assert_eq!(HOME_INDICATOR_PILL_W_PX, 134.0);
        assert_eq!(HOME_INDICATOR_PILL_H_PX, 5.0);
        assert_eq!(HOME_INDICATOR_BOTTOM_PX, 8.0);
        assert_eq!(HOME_RELEASE_VY_PT_S, -800.0);
        assert_eq!(HOME_DY_FRAC, 0.25);
        assert_eq!(HOME_DY_VY_MAX_PT_S, 300.0);
        assert_eq!(SWITCHER_DY_FRAC, 0.12);
        assert_eq!(SWITCHER_PAUSE_VY_PT_S, 150.0);
        assert_eq!(SWITCHER_PAUSE_MS, 120.0);
        assert_eq!(QUICK_SWITCH_DX_PX, 40.0);
        assert_eq!(QUICK_SWITCH_DX_FACTOR, 2.0);
        assert_eq!(CANCEL_SPRING, SpringParams::new(0.32, 1.0));
        assert_eq!(FROM_HOME_RUBBER_PX, 8.0);
        assert_eq!(VELOCITY_WINDOW_MS, 100.0);
    }
}
