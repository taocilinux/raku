//! Render-deadline scheduling math (design §6.7; `docs/external/frame-sched.md`).
//!
//! Portable core of `glaze-compositor`'s `frame_sched.rs`. The compositor
//! owns vblank + GPU; this module owns the deterministic arithmetic so it
//! is unit-tested without a display. Replaces render-right-after-vblank:
//!
//! `start = next_vblank − (EMA p95 of CPU+GPU render time + 1.0 ms)`.
//!
//! Animations step from target presentation time; missed deadline renders
//! at once and counts `missed` (`raku-core::bench::FrameRecord.missed`).
//! **Nothing external is implemented here**; `frame_sched.rs` is external.

use std::collections::VecDeque;

/// Safety margin added to the render-time estimate, ms (§6.7 `+1.0 ms`).
pub const SAFETY_MARGIN_MS: f64 = 1.0;
/// Default rolling window of render-time samples for p95.
pub const DEFAULT_WINDOW: usize = 120;
/// Default EMA smoothing factor for the p95 estimate.
pub const DEFAULT_EMA_ALPHA: f64 = 0.2;

const NS_PER_MS: f64 = 1_000_000.0;

/// Rolling **p95 render-time estimator** + **EMA smoothing** (§6.7).
///
/// p95 is computed over a bounded window of `CPU+GPU` render times, then
/// smoothed `p95_ema = α·p95 + (1−α)·p95_ema`. Resets on output/mode
/// change via [`DeadlineScheduler::reset`].
#[derive(Debug, Clone)]
pub struct DeadlineScheduler {
    window: VecDeque<f64>,
    capacity: usize,
    p95_ema: f64,
    have_sample: bool,
    ema_alpha: f64,
    margin_ms: f64,
}

impl Default for DeadlineScheduler {
    fn default() -> Self {
        DeadlineScheduler::new(DEFAULT_WINDOW, DEFAULT_EMA_ALPHA, SAFETY_MARGIN_MS)
    }
}

impl DeadlineScheduler {
    /// `capacity` samples; `ema_alpha` ∈ (0,1]; `margin_ms` safety.
    pub fn new(capacity: usize, ema_alpha: f64, margin_ms: f64) -> DeadlineScheduler {
        DeadlineScheduler {
            window: VecDeque::with_capacity(capacity.max(1)),
            capacity: capacity.max(1),
            p95_ema: 0.0,
            have_sample: false,
            ema_alpha: ema_alpha.clamp(f64::MIN_POSITIVE, 1.0),
            margin_ms,
        }
    }

    /// Clear all samples (seed conservative; called on mode/output change).
    pub fn reset(&mut self) {
        self.window.clear();
        self.p95_ema = 0.0;
        self.have_sample = false;
    }

    /// Record a completed frame's render time, ms (`cpu_ms + gpu_ms`).
    /// Non-finite / negative inputs are clamped to 0.
    pub fn record_render_ms(&mut self, render_ms: f64) {
        let v = if render_ms.is_finite() && render_ms > 0.0 {
            render_ms
        } else {
            0.0
        };
        self.window.push_back(v);
        while self.window.len() > self.capacity {
            self.window.pop_front();
        }
        let p95 = crate::bench::percentile(&self.samples(), 95.0);
        self.p95_ema = if self.have_sample {
            self.ema_alpha * p95 + (1.0 - self.ema_alpha) * self.p95_ema
        } else {
            p95
        };
        self.have_sample = true;
    }

    /// Samples in the window, oldest→newest (cloned for stats).
    pub fn samples(&self) -> Vec<f64> {
        self.window.iter().copied().collect()
    }

    /// Raw (unsmoothed) p95 of the current window, ms.
    pub fn raw_p95_ms(&self) -> f64 {
        crate::bench::percentile(&self.samples(), 95.0)
    }

    /// **EMA-smoothed p95** render time, ms (0 before first sample;
    /// conservative seed on first sample).
    pub fn p95_ms(&self) -> f64 {
        self.p95_ema
    }

    /// Total render budget, ms: `p95 + margin`.
    pub fn render_budget_ms(&self) -> f64 {
        self.p95_ms() + self.margin_ms
    }

    /// **Render start deadline**, ns: `next_vblank_ns − (budget_ns)`,
    /// saturating at 0 (`docs/external/frame-sched.md`).
    pub fn render_start_ns(&self, next_vblank_ns: u64) -> u64 {
        let budget_ns = (self.render_budget_ms() * NS_PER_MS) as u64;
        next_vblank_ns.saturating_sub(budget_ns)
    }

    /// Whether rendering finished after the target vblank (`missed`).
    /// `render_done_ns` vs `target_vblank_ns`, same clock.
    pub fn is_missed(render_done_ns: u64, target_vblank_ns: u64) -> bool {
        render_done_ns > target_vblank_ns
    }

    /// Whether a frame rendered at `render_done_ns` for `target_vblank_ns`
    /// missed (instance convenience).
    pub fn missed(&self, render_done_ns: u64, target_vblank_ns: u64) -> bool {
        Self::is_missed(render_done_ns, target_vblank_ns)
    }
}

/// **Idle → no render, no flips** tracker (§6.8; `docs/external/frame-sched.md`).
///
/// Nothing changing → not rendered; only damage marks output dirty. The
/// §6.8 "clock only" minute tick is a `scene="<scenario>:minute-tick"`
/// frame (`raku-core::bench`), not tracked here.
#[derive(Debug, Clone, Default)]
pub struct IdleTracker {
    dirty: bool,
}

impl IdleTracker {
    /// Nothing pending → `should_render() == false`.
    pub fn new() -> IdleTracker {
        IdleTracker::default()
    }

    /// Mark output dirty (damage); next frame should render.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Clear dirty after a rendered frame.
    pub fn mark_rendered(&mut self) {
        self.dirty = false;
    }

    /// Whether anything changed since last render.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Whether to render this vsync: `dirty` only; idle → no render.
    pub fn should_render(&self) -> bool {
        self.dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_conservative_and_seeds_first_sample() {
        let mut s = DeadlineScheduler::default();
        assert_eq!(s.p95_ms(), 0.0);
        assert_eq!(s.render_budget_ms(), SAFETY_MARGIN_MS);
        s.record_render_ms(4.0);
        assert_eq!(s.p95_ms(), 4.0); // seed on first sample
    }

    #[test]
    fn p95_and_margin_math() {
        let mut s = DeadlineScheduler::new(100, 1.0, SAFETY_MARGIN_MS); // alpha=1 → no smoothing
        for i in 1..=100 {
            s.record_render_ms(i as f64);
        }
        // p95 of 1..=100 nearest-rank = 95
        assert_eq!(s.raw_p95_ms(), 95.0);
        assert_eq!(s.p95_ms(), 95.0);
        assert_eq!(s.render_budget_ms(), 95.0 + SAFETY_MARGIN_MS);
    }

    #[test]
    fn ema_smoothing() {
        let mut s = DeadlineScheduler::new(10, 0.5, 0.0);
        s.record_render_ms(10.0); // p95=10, ema=10
        s.record_render_ms(10.0);
        assert_eq!(s.p95_ms(), 10.0);
        // a spike raises p95; ema moves halfway
        let before = s.p95_ms();
        s.record_render_ms(100.0);
        let raw = s.raw_p95_ms();
        assert!(raw > before);
        assert!(
            s.p95_ms() > before && s.p95_ms() < raw,
            "ema {} raw {}",
            s.p95_ms(),
            raw
        );
    }

    #[test]
    fn render_start_is_next_vblank_minus_budget_saturating() {
        let mut s = DeadlineScheduler::new(100, 1.0, SAFETY_MARGIN_MS);
        s.record_render_ms(4.0); // p95=4ms; budget=5ms=5_000_000ns
        let next_vblank = 100_000_000u64; // 100ms
        assert_eq!(s.render_start_ns(next_vblank), next_vblank - 5_000_000);
        // never schedule before time zero
        let mut early = DeadlineScheduler::new(100, 1.0, SAFETY_MARGIN_MS);
        early.record_render_ms(4.0);
        assert_eq!(early.render_start_ns(1_000_000), 0);
    }

    #[test]
    fn missed_when_done_after_target() {
        assert!(!DeadlineScheduler::is_missed(100, 100));
        assert!(DeadlineScheduler::is_missed(101, 100));
        assert!(!DeadlineScheduler::is_missed(99, 100));
    }

    #[test]
    fn window_bounded_and_input_sanitised() {
        let mut s = DeadlineScheduler::new(3, 1.0, 0.0);
        for _ in 0..10 {
            s.record_render_ms(8.0);
        }
        assert_eq!(s.samples().len(), 3);
        s.record_render_ms(f64::NAN);
        s.record_render_ms(-5.0);
        s.record_render_ms(f64::INFINITY);
        // non-finite/negative clamped to 0; window still bounded
        assert!(s.samples().len() <= 3);
        assert!(s.samples().iter().all(|x| x.is_finite() && *x >= 0.0));
    }

    #[test]
    fn reset_clears() {
        let mut s = DeadlineScheduler::default();
        s.record_render_ms(4.0);
        s.reset();
        assert_eq!(s.p95_ms(), 0.0);
        assert!(s.samples().is_empty());
    }

    #[test]
    fn idle_tracker_no_render_when_clean() {
        let mut idle = IdleTracker::new();
        assert!(!idle.should_render()); // idle → no render, no flips
        idle.mark_dirty();
        assert!(idle.should_render());
        idle.mark_rendered();
        assert!(!idle.should_render());
    }
}
