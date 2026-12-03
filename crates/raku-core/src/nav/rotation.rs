//! Rotation model (design §4.4).
//!
//! `iio-sensor-proxy` (`net.hadess.SensorProxy`) → compositor output
//! transform is **external**; this is the portable model:
//!
//! - snap sensor angle to the nearest 90° ([`Orientation`]);
//! - debounce **400 ms** of stable orientation
//!   ([`ROTATION_DEBOUNCE_MS`]);
//! - sequence: snapshot old frame → configure apps with new size
//!   (**ack timeout 250 ms**, [`ROTATION_ACK_TIMEOUT_MS`]) → animate
//!   snapshot rotating 90° with spring `rotate` `(0.45, 1.0)`
//!   ([`motion::ROTATE`]) while crossfading to first new frame at
//!   `p > 0.6` ([`ROTATION_CROSSFADE_P`]);
//! - **app PID unchanged** (no respawn; `xdg_toplevel` re-configured);
//! - touch transformed with output;
//! - phone home stays portrait; apps follow unless `rotation_lock`.
//!
//! GM3 acceptance "rotation with `foot` keeps PID and re-configures
//! within 250 ms" is compositor-side; this model emits the event and
//! carries [`ROTATION_ACK_TIMEOUT_MS`]. External:
//! `docs/external/gm3-navigation.md`.

use crate::motion::{self, SpringParams};

/// Screen orientation, degrees clockwise from portrait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Orientation {
    #[default]
    Portrait = 0,
    Landscape = 90,
    PortraitInverted = 180,
    LandscapeInverted = 270,
}

impl Orientation {
    /// Degrees clockwise.
    pub const fn degrees(self) -> u16 {
        match self {
            Orientation::Portrait => 0,
            Orientation::Landscape => 90,
            Orientation::PortraitInverted => 180,
            Orientation::LandscapeInverted => 270,
        }
    }

    /// Snap a sensor angle (degrees, any range) to the nearest 90°,
    /// normalised `0/90/180/270`. Ties round up.
    pub fn from_sensor_angle_deg(angle: f64) -> Orientation {
        let a = angle.rem_euclid(360.0);
        let snapped = ((a / 90.0).round() as i64 * 90).rem_euclid(360);
        match snapped {
            90 => Orientation::Landscape,
            180 => Orientation::PortraitInverted,
            270 => Orientation::LandscapeInverted,
            _ => Orientation::Portrait,
        }
    }

    /// Every orientation, stable order.
    pub const ALL: [Orientation; 4] = [
        Orientation::Portrait,
        Orientation::Landscape,
        Orientation::PortraitInverted,
        Orientation::LandscapeInverted,
    ];

    pub fn is_landscape(self) -> bool {
        matches!(
            self,
            Orientation::Landscape | Orientation::LandscapeInverted
        )
    }

    pub fn is_portrait(self) -> bool {
        !self.is_landscape()
    }

    /// Rotate by `n` quarter-turns clockwise.
    pub fn rotated(self, n: i32) -> Orientation {
        Orientation::from_sensor_angle_deg(self.degrees() as f64 + 90.0 * n as f64)
    }
}

/// Debounce stable orientation, ms (§4.4).
pub const ROTATION_DEBOUNCE_MS: f64 = 400.0;
/// Configure ack timeout, ms (§4.4 convergence freeze; re-configure
/// within 250 ms).
pub const ROTATION_ACK_TIMEOUT_MS: f64 = 250.0;
/// Crossfade to first new frame at `p > 0.6` (§4.4).
pub const ROTATION_CROSSFADE_P: f64 = 0.6;
/// Rotation spring `rotate` `(0.45, 1.0)` (§5.1 [`motion::ROTATE`]).
pub const ROTATION_SPRING: SpringParams = motion::ROTATE;

/// Emitted once orientation has been stable for [`ROTATION_DEBOUNCE_MS`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationEvent {
    pub from: Orientation,
    pub to: Orientation,
    /// Snapshot old frame first (§4.4).
    pub snapshot_old_frame: bool,
    /// Apps configured with new size; ack timeout [`ROTATION_ACK_TIMEOUT_MS`].
    pub configure_timeout_ms: f64,
    /// App PID is unchanged.
    pub pid_unchanged: bool,
    pub spring: SpringParams,
    pub crossfade_at_p: f64,
}

/// Portable rotation controller.
#[derive(Debug, Clone)]
pub struct RotationController {
    current: Orientation,
    pending: Option<(Orientation, f64)>,
    rotation_lock: bool,
    /// Phone home stays portrait; apps follow unless `rotation_lock`.
    home_portrait: bool,
    on_home: bool,
    debounce_ms: f64,
    ack_timeout_ms: f64,
}

impl RotationController {
    pub fn new(current: Orientation) -> Self {
        Self {
            current,
            pending: None,
            rotation_lock: false,
            home_portrait: true,
            on_home: false,
            debounce_ms: ROTATION_DEBOUNCE_MS,
            ack_timeout_ms: ROTATION_ACK_TIMEOUT_MS,
        }
    }

    pub fn current(&self) -> Orientation {
        self.current
    }

    pub fn is_locked(&self) -> bool {
        self.rotation_lock
    }

    pub fn set_rotation_lock(&mut self, locked: bool) {
        self.rotation_lock = locked;
        if locked {
            self.pending = None;
        }
    }

    pub fn set_home_portrait(&mut self, v: bool) {
        self.home_portrait = v;
    }

    pub fn set_on_home(&mut self, on_home: bool) {
        self.on_home = on_home;
    }

    fn locked_out(&self) -> bool {
        self.rotation_lock || (self.home_portrait && self.on_home)
    }

    /// Feed a sensor orientation. Starts/continues debounce; returns an
    /// event once `o` has been stable for [`ROTATION_DEBOUNCE_MS`].
    pub fn on_orientation(&mut self, o: Orientation, now_ms: f64) -> Option<RotationEvent> {
        if self.locked_out() {
            self.pending = None;
            return None;
        }
        if o == self.current {
            self.pending = None;
            return None;
        }
        match self.pending {
            Some((p, since)) if p == o => {
                if now_ms - since >= self.debounce_ms {
                    self.commit(o)
                } else {
                    None
                }
            }
            _ => {
                self.pending = Some((o, now_ms));
                None
            }
        }
    }

    /// Called on a timer while pending; completes debounce.
    pub fn poll(&mut self, now_ms: f64) -> Option<RotationEvent> {
        if self.locked_out() {
            self.pending = None;
            return None;
        }
        match self.pending {
            Some((o, since)) if now_ms - since >= self.debounce_ms => self.commit(o),
            _ => None,
        }
    }

    fn commit(&mut self, o: Orientation) -> Option<RotationEvent> {
        let from = self.current;
        self.current = o;
        self.pending = None;
        if from == o {
            return None;
        }
        Some(RotationEvent {
            from,
            to: o,
            snapshot_old_frame: true,
            configure_timeout_ms: self.ack_timeout_ms,
            pid_unchanged: true,
            spring: ROTATION_SPRING,
            crossfade_at_p: ROTATION_CROSSFADE_P,
        })
    }

    /// Ack timeout for `xdg_toplevel` configure, ms.
    pub fn ack_timeout_ms(&self) -> f64 {
        self.ack_timeout_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_to_90() {
        assert_eq!(
            Orientation::from_sensor_angle_deg(0.0),
            Orientation::Portrait
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(44.0),
            Orientation::Portrait
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(46.0),
            Orientation::Landscape
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(90.0),
            Orientation::Landscape
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(135.0),
            Orientation::PortraitInverted
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(180.0),
            Orientation::PortraitInverted
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(270.0),
            Orientation::LandscapeInverted
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(359.0),
            Orientation::Portrait
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(-90.0),
            Orientation::LandscapeInverted
        );
        assert_eq!(
            Orientation::from_sensor_angle_deg(450.0),
            Orientation::Landscape
        );
        assert_eq!(Orientation::Portrait.degrees(), 0);
        assert_eq!(Orientation::Landscape.degrees(), 90);
        assert!(Orientation::Landscape.is_landscape());
        assert!(Orientation::Portrait.is_portrait());
        assert_eq!(Orientation::Portrait.rotated(1), Orientation::Landscape);
        assert_eq!(
            Orientation::Portrait.rotated(-1),
            Orientation::LandscapeInverted
        );
        assert_eq!(Orientation::ALL.len(), 4);
    }

    #[test]
    fn debounce_400ms() {
        let mut c = RotationController::new(Orientation::Portrait);
        c.set_on_home(false);
        // first report starts debounce
        assert!(c.on_orientation(Orientation::Landscape, 0.0).is_none());
        // not stable long enough
        assert!(c.on_orientation(Orientation::Landscape, 200.0).is_none());
        assert!(c.poll(399.0).is_none());
        // stable 400ms → event
        let ev = c
            .on_orientation(Orientation::Landscape, 400.0)
            .expect("event");
        assert_eq!(ev.from, Orientation::Portrait);
        assert_eq!(ev.to, Orientation::Landscape);
        assert_eq!(c.current(), Orientation::Landscape);
        assert_eq!(ROTATION_DEBOUNCE_MS, 400.0);
    }

    #[test]
    fn unstable_resets_debounce() {
        let mut c = RotationController::new(Orientation::Portrait);
        c.set_on_home(false);
        assert!(c.on_orientation(Orientation::Landscape, 0.0).is_none());
        assert!(c.on_orientation(Orientation::Landscape, 200.0).is_none());
        // flip back before 400ms → cancels pending
        assert!(c.on_orientation(Orientation::Portrait, 300.0).is_none());
        assert!(c.poll(1000.0).is_none());
        assert_eq!(c.current(), Orientation::Portrait);
        // flapping to another orientation restarts timer
        assert!(
            c.on_orientation(Orientation::PortraitInverted, 1100.0)
                .is_none()
        );
        assert!(c.poll(1499.0).is_none());
        assert!(c.poll(1500.0).is_some());
        assert_eq!(c.current(), Orientation::PortraitInverted);
    }

    #[test]
    fn event_carries_sequence_numbers() {
        let mut c = RotationController::new(Orientation::Portrait);
        c.set_on_home(false);
        c.on_orientation(Orientation::Landscape, 0.0);
        let ev = c.poll(400.0).unwrap();
        assert!(ev.snapshot_old_frame);
        assert_eq!(ev.configure_timeout_ms, ROTATION_ACK_TIMEOUT_MS);
        assert_eq!(ev.configure_timeout_ms, 250.0); // re-configure within 250 ms
        assert!(ev.pid_unchanged); // rotation keeps PID
        assert_eq!(ev.spring, motion::ROTATE);
        assert_eq!(ev.spring, SpringParams::new(0.45, 1.0));
        assert_eq!(ev.crossfade_at_p, ROTATION_CROSSFADE_P);
        assert_eq!(ev.crossfade_at_p, 0.6);
    }

    #[test]
    fn rotation_lock() {
        let mut c = RotationController::new(Orientation::Portrait);
        c.set_on_home(false);
        c.set_rotation_lock(true);
        assert!(c.is_locked());
        assert!(c.on_orientation(Orientation::Landscape, 0.0).is_none());
        assert!(c.poll(1000.0).is_none());
        assert_eq!(c.current(), Orientation::Portrait);
        // unlock: sensor reports current → stays
        c.set_rotation_lock(false);
        assert!(c.on_orientation(Orientation::Portrait, 1100.0).is_none());
    }

    #[test]
    fn phone_home_stays_portrait() {
        let mut c = RotationController::new(Orientation::Portrait);
        c.set_on_home(true); // home_portrait default true
        assert!(c.on_orientation(Orientation::Landscape, 0.0).is_none());
        assert!(c.poll(1000.0).is_none());
        assert_eq!(c.current(), Orientation::Portrait);
        // apps follow when not on home
        c.set_on_home(false);
        c.on_orientation(Orientation::Landscape, 1100.0);
        assert!(c.poll(1500.0).is_some());
    }
}
