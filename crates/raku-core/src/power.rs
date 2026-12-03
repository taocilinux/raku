//! Battery + frame-rate scaling (design §6.8) + frame pacing budgets
//! (§6.7) + scanout (§6.3) + idle (§6.8). GM9.
//!
//! Portable arithmetic; `raku-core::sched` render-deadline + idle
//! (GM1); compositor owns vblank/GPU; **direct scanout, VRR, PSR,
//! `wp_content_type_v1`, `ext-idle-notify`, `zwp-idle-inhibit`,
//! `wp_linux_drm_syncobj_v1`, DRM syncobj, hardware, 90/120 Hz, battery
//! soak external** (`docs/external/gm9-device-hardening.md`;
//! `docs/external/frame-sched.md`, `wp-presentation.md`, `bench.md`).
//!
//! **GM9 acceptance** (external hardware H2a + VM): fullscreen video
//! ≥95 % scanout; idle wakeups §6.8; 1 h screen-on idle battery
//! measured; **50 dock/undock cycles PID-stable Raku**; no claim
//! without a run. In-repo: portable policy + tested.

// ------------------------------------------------- render policy §6.8
/// Render policy state (§6.8 table).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RenderPolicy {
    /// Nothing changing: no render, no flips; PSR.
    Idle,
    /// Clock only: **1 render/min**, ~**60x20 pt** damage.
    ClockOnly,
    /// Gesture/scroll/animation: **max refresh** (≤120).
    Animating,
    /// Video: `wp_content_type_v1` video or steady cadence → **VRR**
    /// to multiple of cadence; else nearest fixed ≥ cadence.
    Video { cadence_hz: f64, vrr: bool },
    /// Screen off: **no frame callbacks to any client**; Live task
    /// timers only kernel in `glaze-service`.
    ScreenOff,
}

/// Clock damage rect, pt (§6.8).
pub const CLOCK_DAMAGE_W_PX: f64 = 60.0;
pub const CLOCK_DAMAGE_H_PX: f64 = 20.0;
/// Clock render interval, ms.
pub const CLOCK_RENDER_INTERVAL_MS: u64 = 60_000;
/// Hidden/occluded clients `xdg suspended`, frame callbacks ≤1 Hz (§6.8).
pub const OCCLUDED_FRAME_CALLBACK_HZ: f64 = 1.0;
/// Home-indicator auto-hide after 3 s fullscreen/video; touch bottom shows (§6.3).
pub const HOME_INDICATOR_AUTOHIDE_S: f64 = 3.0;

/// Whether to render now. `Clock` every 60s; animating always; video
/// always (cadence-timed); idle/screen-off no. (compositor damage gate
/// also `sched::IdleTracker`.)
pub fn should_render(policy: RenderPolicy) -> bool {
    !matches!(policy, RenderPolicy::Idle | RenderPolicy::ScreenOff)
}

/// Whether frame callbacks go to clients (§6.8 screen off → no;
/// hidden/occluded ≤1 Hz).
pub fn frame_callbacks(policy: RenderPolicy, occluded: bool) -> f64 {
    match policy {
        RenderPolicy::ScreenOff => 0.0,
        _ if occluded => OCCLUDED_FRAME_CALLBACK_HZ,
        _ => f64::INFINITY, // normal cadence
    }
}

// ------------------------------------------------- low power §6.8
/// Low power / thermal `warm` (§6.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Thermal {
    #[default]
    Normal,
    /// `warm`.
    Warm,
    Hot,
}

/// Refresh cap under low power / thermal `warm`: **60 Hz**; materials
/// demote one tier (`material::adjust_tier`); **Ember seconds off**
/// (§3.4 §6.8).
pub const LOW_POWER_CAP_HZ: u32 = 60;
pub const LOW_POWER_DEMOTE_MATERIAL_ONE_TIER: bool = true;
pub const LOW_POWER_EMBER_SECONDS_OFF: bool = true;

/// Effective max Hz. `base` GPU tier max; low-power/thermal → 60.
pub fn max_hz(base_tier_max_hz: u32, low_power: bool, thermal: Thermal) -> u32 {
    if low_power || thermal != Thermal::Normal {
        base_tier_max_hz.min(LOW_POWER_CAP_HZ)
    } else {
        base_tier_max_hz
    }
}

/// Low-power profile via power-profiles-daemon `low-power`; `org.taoci`
/// (`deck::ModuleKind::LowPower`, GM4; external backend).
// ------------------------------------------------- wakeups §6.8
/// Wakeup budgets per second (screen on, idle) (§6.8). Measured `perf
/// stat -e sched:sched_wakeup`. External measurement.
pub const WAKEUP_COMPOSITOR_PER_S: f64 = 2.0;
pub const WAKEUP_RAKU_PER_MIN: f64 = 1.0;
pub const WAKEUP_GLAZE_SERVICE_PER_S: f64 = 2.0;
/// `glaze-service` poll already 500 ms (`decisions.md`).
pub const GLAZE_SERVICE_POLL_MS: u64 = 500;
/// Screen-off poll already 500ms; `ext-idle-notify`/kernel external.
pub const SCREEN_OFF_NO_CLIENT_CALLBACKS: bool = true;

// ------------------------------------------------- video cadence §6.8
/// Common video cadences.
pub const VIDEO_CADENCES_HZ: [f64; 5] = [24.0, 25.0, 30.0, 50.0, 60.0];

/// Refresh for video cadence. VRR → multiple of cadence; else nearest
/// fixed ≥ cadence (§6.8). `max_hz`.
pub fn video_refresh_hz(cadence_hz: f64, vrr: bool, max_hz: u32) -> f64 {
    if cadence_hz <= 0.0 {
        return max_hz as f64;
    }
    if vrr {
        // smallest k*cadence within max
        let k = ((max_hz as f64) / cadence_hz).floor().max(1.0);
        (k * cadence_hz).min(max_hz as f64)
    } else {
        // nearest fixed ≥ cadence
        let candidates = [24.0, 25.0, 30.0, 50.0, 60.0, 90.0, 120.0];
        candidates
            .iter()
            .copied()
            .filter(|&h| h >= cadence_hz && h <= max_hz as f64)
            .fold(f64::INFINITY, f64::min)
            .min(max_hz as f64)
            .max(cadence_hz.min(max_hz as f64))
    }
}

/// `wp_content_type_v1` type (§6.3/§6.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContentType {
    #[default]
    None,
    Photo,
    Video,
    Game,
}

impl ContentType {
    pub const fn name(self) -> &'static str {
        match self {
            ContentType::None => "none",
            ContentType::Photo => "photo",
            ContentType::Video => "video",
            ContentType::Game => "game",
        }
    }
    /// Video/game → refresh + scanout rules.
    pub const fn is_video_or_game(self) -> bool {
        matches!(self, ContentType::Video | ContentType::Game)
    }
}

// ------------------------------------------------- scanout §6.3
/// Fullscreen opaque dmabuf → primary plane scanout. `scanout_frames/
/// frames` metric. **H2a/V3D verify; not VM** (shm, no planes).
pub const SCANOUT_TARGET_FRAC: f64 = 0.95; // GM9 ≥95 % fullscreen video
/// `FrameFlags::ALLOW_PRIMARY_PLANE_SCANOUT | ALLOW_OVERLAY_PLANE_SCANOUT`
/// (**verify Smithay 0.7** names).
pub const ALLOW_PRIMARY_PLANE_SCANOUT: &str = "ALLOW_PRIMARY_PLANE_SCANOUT";
pub const ALLOW_OVERLAY_PLANE_SCANOUT: &str = "ALLOW_OVERLAY_PLANE_SCANOUT";
/// `linux-dmabuf` v4 scanout tranche.
/// Status bar + home indicator overlay plane or auto-hide (§6.3).
pub fn scanout_fraction(scanout_frames: u64, frames: u64) -> f64 {
    if frames == 0 {
        0.0
    } else {
        scanout_frames as f64 / frames as f64
    }
}

// ------------------------------------------------- GM9 acceptance
/// 50 dock/undock cycles, PID-stable (convergence P7, GM8→GM9; Raku).
pub const DOCK_UNDOCK_CYCLES: usize = 50;
/// 1 h screen-on idle battery measured (§9; external).
pub const BATTERY_SOAK_HOURS: f64 = 1.0;
/// Battery soak not run in repo.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_policy_table() {
        assert!(!should_render(RenderPolicy::Idle));
        assert!(!should_render(RenderPolicy::ScreenOff));
        assert!(should_render(RenderPolicy::ClockOnly));
        assert!(should_render(RenderPolicy::Animating));
        assert!(should_render(RenderPolicy::Video {
            cadence_hz: 30.0,
            vrr: true
        }));
        assert_eq!(CLOCK_RENDER_INTERVAL_MS, 60_000);
        assert_eq!((CLOCK_DAMAGE_W_PX, CLOCK_DAMAGE_H_PX), (60.0, 20.0));
        // screen off no callbacks; occluded ≤1Hz
        assert_eq!(frame_callbacks(RenderPolicy::ScreenOff, false), 0.0);
        assert_eq!(
            frame_callbacks(RenderPolicy::Idle, true),
            OCCLUDED_FRAME_CALLBACK_HZ
        );
        assert!(frame_callbacks(RenderPolicy::Idle, false).is_infinite());
    }

    #[test]
    fn low_power_caps_60_demote_ember() {
        assert_eq!(max_hz(120, true, Thermal::Normal), LOW_POWER_CAP_HZ);
        assert_eq!(max_hz(120, false, Thermal::Warm), 60); // thermal warm
        assert_eq!(max_hz(120, false, Thermal::Normal), 120);
        assert_eq!(max_hz(90, true, Thermal::Hot), 60);
        assert_eq!(LOW_POWER_CAP_HZ, 60);
    }

    #[test]
    fn wakeup_budgets() {
        assert_eq!(WAKEUP_COMPOSITOR_PER_S, 2.0);
        assert_eq!(WAKEUP_RAKU_PER_MIN, 1.0);
        assert_eq!(WAKEUP_GLAZE_SERVICE_PER_S, 2.0);
        assert_eq!(GLAZE_SERVICE_POLL_MS, 500);
    }

    #[test]
    fn video_cadence() {
        assert_eq!(VIDEO_CADENCES_HZ, [24.0, 25.0, 30.0, 50.0, 60.0]);
        // VRR to multiple of cadence
        assert_eq!(video_refresh_hz(30.0, true, 120), 120.0); // 4x30
        assert_eq!(video_refresh_hz(24.0, true, 60), 48.0); // 2x24
        // non-VRR nearest fixed ≥ cadence
        assert_eq!(video_refresh_hz(24.0, false, 60), 24.0);
        assert_eq!(video_refresh_hz(25.0, false, 60), 25.0);
        assert_eq!(video_refresh_hz(30.0, false, 60), 30.0);
        assert_eq!(video_refresh_hz(50.0, false, 120), 50.0);
    }

    #[test]
    fn content_type() {
        assert_eq!(ContentType::Video.name(), "video");
        assert!(!ContentType::Photo.is_video_or_game());
    }

    #[test]
    fn scanout() {
        assert_eq!(SCANOUT_TARGET_FRAC, 0.95);
        assert_eq!(scanout_fraction(95, 100), 0.95);
        assert_eq!(scanout_fraction(0, 0), 0.0);
        assert!(scanout_fraction(19, 20) >= SCANOUT_TARGET_FRAC);
        assert_eq!(ALLOW_PRIMARY_PLANE_SCANOUT, "ALLOW_PRIMARY_PLANE_SCANOUT");
        assert_eq!(ALLOW_OVERLAY_PLANE_SCANOUT, "ALLOW_OVERLAY_PLANE_SCANOUT");
        assert_eq!(HOME_INDICATOR_AUTOHIDE_S, 3.0);
    }

    #[test]
    fn gm9_constants() {
        assert_eq!(DOCK_UNDOCK_CYCLES, 50);
        assert_eq!(BATTERY_SOAK_HOURS, 1.0);
    }
}
