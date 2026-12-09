//! Motion system (design §5): analytic springs, rubber-banding, projection.
//!
//! Springs are `(response s, damping ratio ζ)`, unit mass `k = ω₀²`,
//! `c = 2ζω₀`, `ω₀ = 2π / response`. The closed form is evaluated at any time;
//! retargeting keeps current `(x, v)`. Reduced motion is applied by callers
//! (all springs instant; 150 ms crossfade for open/close).
//!
//! - ζ < 1: `x(t) = x* + e^(−ζω₀t)(A cos ω_d t + B sin ω_d t)`,
//!   `ω_d = ω₀√(1−ζ²)`, `A = x₀ − x*`, `B = (v₀ + ζω₀A)/ω_d`.
//! - ζ = 1: `x(t) = x* + (A + (v₀ + ω₀A) t) e^(−ω₀t)`.
//! - ζ > 1: sum of two decaying exponentials (not in the design table, but
//!   handled so callers can pass any damping).
//!
//! Settled when `|x − x*| < 0.5` (physical px, or 0.001 normalised) and
//! `|v| < 0.5 px` per frame (at `fps`, `|v| / fps < 0.5`).

use std::f64::consts::PI;

/// Spring token parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    /// Time constant in seconds.
    pub response: f64,
    /// Damping ratio ζ: 1 = critical, < 1 underdamped, > 1 overdamped.
    pub damping_ratio: f64,
}

impl SpringParams {
    pub const fn new(response: f64, damping_ratio: f64) -> SpringParams {
        SpringParams {
            response,
            damping_ratio,
        }
    }

    /// `[motion] speed` scales response; `style = snappy` is `SNAPPY_SPEED`.
    pub fn scaled(self, speed: f64) -> SpringParams {
        SpringParams {
            response: self.response * speed,
            damping_ratio: self.damping_ratio,
        }
    }

    /// Natural frequency ω₀ (rad/s).
    pub fn omega0(self) -> f64 {
        2.0 * PI / self.response
    }
}

/// `style = snappy`: response 0.65x.
pub const SNAPPY_SPEED: f64 = 0.65;

/// Reduced-motion open/close crossfade, ms (design §5.1).
pub const REDUCED_MOTION_CROSSFADE_MS: u64 = 150;

pub const DEFAULT: SpringParams = SpringParams::new(0.35, 1.0);
/// App open from icon (shared-element rect morph); overshoot 0.5 %.
pub const OPEN: SpringParams = SpringParams::new(0.46, 0.86);
/// Close to icon / switcher, back; overshoot 0.1 %.
pub const CLOSE: SpringParams = SpringParams::new(0.40, 0.90);
/// Notifications, Quick deck release; overshoot 4.5 % (the visible settle of CN phones).
pub const SHEET: SpringParams = SpringParams::new(0.50, 0.70);
/// Page snap, scrub.
pub const PAGE: SpringParams = SpringParams::new(0.42, 1.0);
/// Touch-down: icons scale to 0.92, sliders 1.04.
pub const PRESS: SpringParams = SpringParams::new(0.22, 0.70);
/// Edit-mode neighbours; overshoot 1 %.
pub const REFLOW: SpringParams = SpringParams::new(0.32, 0.82);
/// Ember shape; overshoot 2.5 %.
pub const EMBER: SpringParams = SpringParams::new(0.45, 0.76);
/// Keyboard + app resize.
pub const KBD: SpringParams = SpringParams::new(0.38, 1.0);
/// Rotation.
pub const ROTATE: SpringParams = SpringParams::new(0.45, 1.0);
/// Folder open and close; overshoot 4.5 %.
pub const FOLDER: SpringParams = SpringParams::new(0.42, 0.70);
/// Lock screen to home; overshoot 0.1 %.
pub const UNLOCK: SpringParams = SpringParams::new(0.55, 0.90);
/// Switcher entry, card snap, dismiss; overshoot 0.3 %.
pub const RECENTS: SpringParams = SpringParams::new(0.45, 0.88);

/// All tokens, stable order (tests).
pub const ALL: [(&str, SpringParams); 13] = [
    ("default", DEFAULT),
    ("open", OPEN),
    ("close", CLOSE),
    ("sheet", SHEET),
    ("page", PAGE),
    ("press", PRESS),
    ("reflow", REFLOW),
    ("ember", EMBER),
    ("kbd", KBD),
    ("rotate", ROTATE),
    ("folder", FOLDER),
    ("unlock", UNLOCK),
    ("recents", RECENTS),
];

/// Settled tolerances (design §5.1).
pub const SETTLED_POS_PX: f64 = 0.5;
pub const SETTLED_POS_NORMALISED: f64 = 0.001;
pub const SETTLED_VEL_PER_FRAME_PX: f64 = 0.5;

/// Sample the analytic spring at `t` seconds after start.
/// Returns `(x, v)`. `x0` = start, `v0` = start velocity, `target` = x*.
pub fn sample(params: SpringParams, target: f64, x0: f64, v0: f64, t: f64) -> (f64, f64) {
    if t <= 0.0 {
        return (x0, v0);
    }
    let w0 = params.omega0();
    let z = params.damping_ratio;
    let a = x0 - target;
    if z < 1.0 {
        let wd = w0 * (1.0 - z * z).sqrt();
        let b = (v0 + z * w0 * a) / wd;
        let e = (-z * w0 * t).exp();
        let (c, s) = ((wd * t).cos(), (wd * t).sin());
        let x = target + e * (a * c + b * s);
        let v = e * (-z * w0 * (a * c + b * s) + wd * (-a * s + b * c));
        (x, v)
    } else if z == 1.0 {
        let b = v0 + w0 * a;
        let e = (-w0 * t).exp();
        (target + (a + b * t) * e, (b - w0 * (a + b * t)) * e)
    } else {
        let root = (z * z - 1.0).sqrt() * w0;
        let r1 = -z * w0 + root;
        let r2 = -z * w0 - root;
        let c2 = (v0 - r1 * a) / (r2 - r1);
        let c1 = a - c2;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (target + c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }
}

/// Is the spring settled at `t`? Uses `SETTLED_POS_PX` and
/// `SETTLED_VEL_PER_FRAME_PX` at `fps`.
pub fn settled_at(params: SpringParams, target: f64, x0: f64, v0: f64, t: f64, fps: f64) -> bool {
    let (x, v) = sample(params, target, x0, v0, t);
    (x - target).abs() < SETTLED_POS_PX && (v / fps).abs() < SETTLED_VEL_PER_FRAME_PX
}

/// An in-flight spring: current state + target. Retarget keeps `(x, v)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub params: SpringParams,
    pub target: f64,
    x0: f64,
    v0: f64,
    /// Seconds since (re)start.
    pub t: f64,
}

impl Spring {
    pub fn new(params: SpringParams, x0: f64, target: f64) -> Spring {
        Spring {
            params,
            target,
            x0,
            v0: 0.0,
            t: 0.0,
        }
    }

    pub fn with_velocity(params: SpringParams, x0: f64, v0: f64, target: f64) -> Spring {
        Spring {
            params,
            target,
            x0,
            v0,
            t: 0.0,
        }
    }

    /// Current `(x, v)`.
    pub fn value(&self) -> (f64, f64) {
        sample(self.params, self.target, self.x0, self.v0, self.t)
    }

    /// Advance `dt` seconds.
    pub fn advance(&mut self, dt: f64) {
        self.t += dt;
    }

    pub fn settled(&self, pos_tol: f64, vel_per_frame_tol: f64, fps: f64) -> bool {
        let (x, v) = self.value();
        (x - self.target).abs() < pos_tol && (v / fps).abs() < vel_per_frame_tol
    }

    /// Retarget to `new_target` from the current `(x, v)`; velocity is kept.
    pub fn retarget(&mut self, new_target: f64) {
        let (x, v) = self.value();
        self.x0 = x;
        self.v0 = v;
        self.target = new_target;
        self.t = 0.0;
    }
}

/// Fractional overshoot past the target for a `x0=0, v0=0 -> target=1` step:
/// `(peak − 1)`. `open` = 0.5 % ± 0.1 in GM0 acceptance.
pub fn overshoot_fraction(params: SpringParams) -> f64 {
    let z = params.damping_ratio;
    if z >= 1.0 {
        return 0.0; // never overshoots
    }
    // Analytic step-response peak: e^(−ζπ/√(1−ζ²)).
    (-z * PI / (1.0 - z * z).sqrt()).exp()
}

// ------------------------------------------------------------ rubber banding

/// Least-squares slope (units per ms) over `samples` `(t_ms, x)`, restricted
/// to the trailing `window_ms` before the latest sample. Fewer than two
/// usable samples (or zero time spread) → 0. Design §4.1 release velocity;
/// portable stand-in for `glaze-touch` velocity tracker in view layers.
pub fn estimate_velocity(samples: &[(f64, f64)], window_ms: f64) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let t_end = samples
        .iter()
        .map(|s| s.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let window: Vec<(f64, f64)> = samples
        .iter()
        .copied()
        .filter(|s| s.0 >= t_end - window_ms)
        .collect();
    if window.len() < 2 {
        return 0.0;
    }
    let n = window.len() as f64;
    let t_mean = window.iter().map(|s| s.0).sum::<f64>() / n;
    let x_mean = window.iter().map(|s| s.1).sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (t, x) in window {
        num += (t - t_mean) * (x - x_mean);
        den += (t - t_mean) * (t - t_mean);
    }
    if den <= 1e-12 { 0.0 } else { num / den }
}

/// Rolling velocity tracker: push `(t_ms, x)` samples, read release
/// velocity. Fixed capacity (oldest dropped). Portable view-layer helper;
/// compositor-side gestures use `glaze-touch`.
#[derive(Debug, Clone)]
pub struct VelocityTracker {
    samples: Vec<(f64, f64)>,
    capacity: usize,
}

impl VelocityTracker {
    pub fn new(capacity: usize) -> VelocityTracker {
        VelocityTracker {
            samples: Vec::new(),
            capacity: capacity.max(2),
        }
    }

    pub fn push(&mut self, t_ms: f64, x: f64) {
        self.samples.push((t_ms, x));
        if self.samples.len() > self.capacity {
            let excess = self.samples.len() - self.capacity;
            self.samples.drain(..excess);
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// Least-squares velocity over the trailing `window_ms`.
    pub fn velocity(&self, window_ms: f64) -> f64 {
        estimate_velocity(&self.samples, window_ms)
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// Rubber band `f(x) = (1 − 1/(x·c/d + 1))·d`, c = 0.55, `d` = viewport
/// dimension along the axis. `x` is overscroll distance (≥ 0).
pub const RUBBER_C: f64 = 0.55;

pub fn rubber_band(x: f64, d: f64) -> f64 {
    if d <= 0.0 {
        return 0.0;
    }
    (1.0 - 1.0 / (x * RUBBER_C / d + 1.0)) * d
}

/// Signed rubber band for symmetric overscroll.
pub fn rubber_band_signed(x: f64, d: f64) -> f64 {
    x.signum() * rubber_band(x.abs(), d)
}

/// Spring used on release after rubber-banding: (0.40, 1.0).
pub const RUBBER_RELEASE: SpringParams = SpringParams::new(0.40, 1.0);

// --------------------------------------------------------------- projection

/// Deceleration rate for pages and lists (r = 0.998, ≈ v·499 ms).
pub const PROJECT_R_NORMAL: f64 = 0.998;
/// Deceleration rate for the switcher deck (r = 0.99, ≈ v·99 ms).
pub const PROJECT_R_FAST: f64 = 0.99;

/// Where a fling would stop: `x_end = x + v·r/(1−r)`.
/// `v` in pt/ms (same units as `x` per ms), `x` current position.
pub fn project(x: f64, v_pt_per_ms: f64, r: f64) -> f64 {
    x + v_pt_per_ms * r / (1.0 - r)
}

/// Page snap for home paging (design §2.1): snap target =
/// `round((offset + project(v))/W)`, clamped to ±1 page from `start_page`
/// and to `0..page_count`. `offset_pt` = current scroll offset in pt
/// (page index × page width + drag), `velocity_pt_per_ms` signed,
/// `project_r` = [`PROJECT_R_NORMAL`]. `page_width` > 0.
pub fn snap_page(
    offset_pt: f64,
    velocity_pt_per_ms: f64,
    page_width: f64,
    start_page: usize,
    page_count: usize,
    project_r: f64,
) -> usize {
    if page_width <= 0.0 || page_count == 0 {
        return start_page.min(page_count.saturating_sub(1));
    }
    let projected = project(offset_pt, velocity_pt_per_ms, project_r);
    let raw = (projected / page_width).round() as i64;
    let start = start_page as i64;
    let clamped = raw
        .clamp(start - 1, start + 1)
        .clamp(0, page_count as i64 - 1);
    clamped.max(0) as usize
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    #[test]
    fn snap_page_math() {
        let w = 390.0;
        // no movement stays
        assert_eq!(snap_page(0.0, 0.0, w, 0, 3, PROJECT_R_NORMAL), 0);
        // half-page drag + no velocity rounds to nearest
        assert_eq!(snap_page(0.0, 0.0, w, 0, 3, PROJECT_R_NORMAL), 0);
        assert_eq!(snap_page(200.0, 0.0, w, 0, 3, PROJECT_R_NORMAL), 1);
        assert_eq!(snap_page(180.0, 0.0, w, 0, 3, PROJECT_R_NORMAL), 0);
        // fling: velocity projects (v·499ms)
        assert_eq!(snap_page(50.0, 1.0, w, 0, 3, PROJECT_R_NORMAL), 1);
        assert_eq!(snap_page(50.0, -1.0, w, 1, 3, PROJECT_R_NORMAL), 0);
        // clamped to ±1 page from start
        assert_eq!(snap_page(3.0 * w, 0.0, w, 0, 10, PROJECT_R_NORMAL), 1);
        assert_eq!(snap_page(-3.0 * w, 0.0, w, 1, 10, PROJECT_R_NORMAL), 0);
        // clamped to page count
        assert_eq!(snap_page(100.0 * w, 10.0, w, 2, 3, PROJECT_R_NORMAL), 2);
        assert_eq!(snap_page(-100.0 * w, -10.0, w, 0, 3, PROJECT_R_NORMAL), 0);
        // rubber edges: edge page can't go beyond
        assert_eq!(snap_page(0.0, -5.0, w, 0, 3, PROJECT_R_NORMAL), 0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_tokens_match_design() {
        assert_eq!(DEFAULT, SpringParams::new(0.35, 1.0));
        assert_eq!(OPEN, SpringParams::new(0.46, 0.86));
        assert_eq!(CLOSE, SpringParams::new(0.40, 0.90));
        assert_eq!(SHEET, SpringParams::new(0.50, 0.70));
        assert_eq!(PAGE, SpringParams::new(0.42, 1.0));
        assert_eq!(PRESS, SpringParams::new(0.22, 0.70));
        assert_eq!(REFLOW, SpringParams::new(0.32, 0.82));
        assert_eq!(EMBER, SpringParams::new(0.45, 0.76));
        assert_eq!(KBD, SpringParams::new(0.38, 1.0));
        assert_eq!(ROTATE, SpringParams::new(0.45, 1.0));
        assert_eq!(FOLDER, SpringParams::new(0.42, 0.70));
        assert_eq!(UNLOCK, SpringParams::new(0.55, 0.90));
        assert_eq!(RECENTS, SpringParams::new(0.45, 0.88));
        assert_eq!(ALL.len(), 13);
    }

    #[test]
    fn critically_damped_reaches_target() {
        // ζ = 1 closed form: no overshoot, converges.
        let p = SpringParams::new(0.3, 1.0);
        let (x0, v0, target) = (0.0, 5.0, 1.0);
        let (x, _) = sample(p, target, x0, v0, 3.0);
        assert!((x - target).abs() < 1e-4);
        assert!((overshoot_fraction(p) - 0.0).abs() < 1e-3);
        // Known exact value at t=0.
        assert_eq!(sample(p, target, x0, v0, 0.0), (x0, v0));
    }

    #[test]
    fn underdamped_overshoot_open_is_half_percent() {
        // GM0 acceptance: overshoot of `open` = 0.5 % ± 0.1.
        let o = overshoot_fraction(OPEN);
        assert!((o - 0.005).abs() < 0.001, "overshoot={o}");
        // reflow 1 %, ember 2.5 %, close 0.15 %, sheet and folder 4.6 %, unlock 0.15 %.
        assert!((overshoot_fraction(REFLOW) - 0.01).abs() < 0.002);
        assert!((overshoot_fraction(EMBER) - 0.025).abs() < 0.002);
        assert!((overshoot_fraction(CLOSE) - 0.0015).abs() < 0.001);
        assert!((overshoot_fraction(SHEET) - 0.046).abs() < 0.002);
        assert!((overshoot_fraction(FOLDER) - 0.046).abs() < 0.002);
        assert!((overshoot_fraction(UNLOCK) - 0.0015).abs() < 0.001);
    }

    #[test]
    fn overdamped_never_overshoots() {
        let p = SpringParams::new(0.3, 1.5);
        let (x, _) = sample(p, 1.0, 0.0, 0.0, 5.0);
        assert!((x - 1.0).abs() < 1e-3);
        assert!(overshoot_fraction(p) <= 1e-3);
        // Exact at t=0.
        assert_eq!(sample(p, 1.0, 0.0, 0.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn retarget_keeps_velocity() {
        // GM0 acceptance: retarget keeps v.
        let p = OPEN;
        let mut s = Spring::new(p, 0.0, 1.0);
        s.advance(0.1);
        let (x_before, v_before) = s.value();
        let target_before = s.target;
        s.retarget(0.0);
        assert!((s.value().0 - x_before).abs() < 1e-12);
        assert!((s.value().1 - v_before).abs() < 1e-12);
        assert_ne!(s.target, target_before);
        // The new spring starts from current (x, v): continuity in value and slope.
        let eps = 1e-6;
        let (xa, va) = s.value();
        s.advance(eps);
        let (xb, _) = s.value();
        assert!(
            ((xb - xa) / eps - va).abs() < 1e-3,
            "slope after retarget == v"
        );
    }

    #[test]
    fn retarget_continuity_without_restart() {
        let p = SpringParams::new(0.3, 0.9);
        let mut a = Spring::new(p, 0.0, 1.0);
        a.advance(0.05);
        let (x, v) = a.value();
        // Fresh spring seeded with same (x, v, target) matches continued sampling.
        let b = Spring::with_velocity(p, x, v, 1.0);
        let t = 0.07;
        let (xa, va) = a.advance_ret(t).value();
        let (xb, vb) = b.advance_ret(t).value();
        assert!((xa - xb).abs() < 1e-9 && (va - vb).abs() < 1e-9);
    }

    #[test]
    fn settled_thresholds() {
        let p = SpringParams::new(0.2, 1.0);
        assert!(!settled_at(p, 1.0, 0.0, 0.0, 0.0, 60.0));
        assert!(settled_at(p, 1.0, 0.0, 0.0, 3.0, 60.0));
        let s = Spring::new(p, 0.0, 1.0);
        assert!(!s.settled(SETTLED_POS_PX, SETTLED_VEL_PER_FRAME_PX, 60.0));
    }

    #[test]
    fn rubber_band_math() {
        // f(x) = (1 − 1/(x·c/d + 1))·d
        let d = 100.0;
        assert_eq!(rubber_band(0.0, d), 0.0);
        let x = 50.0;
        let expect = (1.0 - 1.0 / (x * 0.55 / d + 1.0)) * d;
        assert!((rubber_band(x, d) - expect).abs() < 1e-12);
        // Monotonic, asymptotic to d.
        assert!(rubber_band(10.0, d) < rubber_band(50.0, d));
        assert!(rubber_band(1e9, d) < d);
        assert_eq!(rubber_band_signed(-x, d), -rubber_band_signed(x, d));
        assert_eq!(RUBBER_RELEASE, SpringParams::new(0.40, 1.0));
    }

    #[test]
    fn projection_math() {
        // x_end = x + v·r/(1−r); v in pt/ms.
        assert!((project(0.0, 1.0, PROJECT_R_NORMAL) - 499.0).abs() < 1e-9);
        assert!((project(100.0, 0.5, PROJECT_R_FAST) - 149.5).abs() < 1e-9);
        assert!((project(100.0, -0.5, PROJECT_R_NORMAL) - (100.0 - 249.5)).abs() < 1e-9);
        assert_eq!(project(10.0, 0.0, PROJECT_R_NORMAL), 10.0);
    }

    #[test]
    fn speed_scaling() {
        assert_eq!(OPEN.scaled(SNAPPY_SPEED).response, OPEN.response * 0.65);
        assert_eq!(OPEN.scaled(1.0), OPEN);
        assert!((OPEN.omega0() - 2.0 * PI / 0.46).abs() < 1e-12);
    }

    #[test]
    fn velocity_estimation_linear() {
        // perfectly linear 1 px/ms
        let samples: Vec<(f64, f64)> = (0..10)
            .map(|i| (i as f64 * 10.0, i as f64 * 10.0))
            .collect();
        assert!((estimate_velocity(&samples, 1000.0) - 1.0).abs() < 1e-9);
        // negative slope
        let samples: Vec<(f64, f64)> = (0..10)
            .map(|i| (i as f64 * 10.0, -i as f64 * 5.0))
            .collect();
        assert!((estimate_velocity(&samples, 1000.0) + 0.5).abs() < 1e-9);
        // stationary → 0
        let samples: Vec<(f64, f64)> = (0..5).map(|i| (i as f64 * 10.0, 3.0)).collect();
        assert_eq!(estimate_velocity(&samples, 1000.0), 0.0);
        // fewer than two samples → 0
        assert_eq!(estimate_velocity(&[], 100.0), 0.0);
        assert_eq!(estimate_velocity(&[(1.0, 1.0)], 100.0), 0.0);
        // zero time spread → 0
        assert_eq!(estimate_velocity(&[(5.0, 0.0), (5.0, 9.0)], 100.0), 0.0);
        // trailing window ignores old samples: slope-10 segment then slope-1
        let mut samples: Vec<(f64, f64)> = (0..5)
            .map(|i| (i as f64 * 10.0, 100.0 * i as f64))
            .collect();
        samples.extend((5..10).map(|i| (i as f64 * 10.0, 400.0 + 10.0 * (i - 5) as f64)));
        let v = estimate_velocity(&samples, 45.0);
        assert!((v - 1.0).abs() < 1e-9, "got {v}");
    }

    #[test]
    fn velocity_tracker_rolling() {
        let mut t = VelocityTracker::new(4);
        assert!(t.is_empty());
        assert_eq!(t.velocity(100.0), 0.0);
        for i in 0..10 {
            t.push(i as f64 * 10.0, i as f64 * 10.0);
        }
        // capacity 4: only last 4 samples retained, still linear
        assert_eq!(t.len(), 4);
        assert!((t.velocity(1000.0) - 1.0).abs() < 1e-9);
        t.clear();
        assert!(t.is_empty());
        assert_eq!(t.velocity(1000.0), 0.0);
        // capacity floor 2
        let mut t2 = VelocityTracker::new(0);
        t2.push(0.0, 0.0);
        t2.push(10.0, 10.0);
        assert!((t2.velocity(100.0) - 1.0).abs() < 1e-9);
    }

    // helper used in tests
    trait AdvanceRet {
        fn advance_ret(self, dt: f64) -> Self;
    }
    impl AdvanceRet for Spring {
        fn advance_ret(mut self, dt: f64) -> Self {
            self.advance(dt);
            self
        }
    }
}
