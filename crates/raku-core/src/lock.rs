//! Lock screen model (design §3.1).
//!
//! **Client**: `raku --lock` over **`ext-session-lock-v1`** (external;
//! `glaze-compositor` `handlers/session_lock.rs`, one lock surface per
//! output, **never a fake fullscreen window**). **PAM** (`pam_unix`,
//! optional `fprintd`) — external; this module is the portable model +
//! PIN policy; verification is injected. See
//! `docs/external/gm4-system-surfaces.md`.
//!
//! Layout (§3.1, §11.2): date Headline at **64 pt** from top; hero clock
//! serif **88/88**; coloured `label_on_wallpaper`; up to **3**
//! notification stacks at bottom; **torch + camera 50 pt pills** at
//! bottom corners (long-press **250 ms** + `light` haptic); lock screen
//! stacks start y404 pitch96 gap12.
//!
//! Unlock: swipe up from bottom (home-bar; [`crate::nav::homebar`]);
//! `progress` drives wallpaper blur-in + clock lift. **PIN pad** on
//! `glass.thick`, **4x3 keys 78 pt circles**. Wrong PIN: horizontal
//! **shake 3 cycles, 8 pt, spring `(0.25, 0.3)`** (reduced motion: red
//! text only). **Wake latency**: power → first lit frame `<= 100 ms`
//! (last buffer kept, DPMS on, no re-render; external).
//!
//! **GM4 acceptance**: lock/unlock 20 cycles; wrong PIN rejected
//! (external PAM/fprintd; model + test verifier here).

use crate::motion::SpringParams;

/// Date Headline top offset, pt.
pub const DATE_TOP_PX: f64 = 64.0;
/// Hero clock serif size/line, pt (`Hero` 88/88, `motion` token; §1.4).
pub const HERO_CLOCK_PX: f64 = 88.0;
/// Up to 3 notification stacks on lock.
pub const MAX_NOTIFICATION_STACKS: usize = 3;
/// §11.2 lock stacks.
pub const STACKS_TOP_PX: f64 = 404.0;
pub const STACK_PITCH_PX: f64 = 96.0;
pub const STACK_GAP_PX: f64 = 12.0;
/// Torch/camera pill size, pt.
pub const PILL_PX: f64 = 50.0;
/// Long-press for torch/camera, ms.
pub const LONG_PRESS_MS: u64 = 250;
/// PIN key circle size, pt.
pub const PIN_KEY_PX: f64 = 78.0;
/// PIN pad grid.
pub const PIN_COLS: usize = 3;
pub const PIN_ROWS: usize = 4;
/// Wrong-PIN shake: cycles, amplitude pt, spring `(0.25, 0.3)`.
pub const SHAKE_CYCLES: u32 = 3;
pub const SHAKE_AMPLITUDE_PX: f64 = 8.0;
pub const SHAKE_SPRING: SpringParams = SpringParams::new(0.25, 0.3);
/// Wake → first lit frame budget, ms.
pub const WAKE_LATENCY_BUDGET_MS: u64 = 100;
/// Lock/unlock cycle count for GM4 acceptance.
pub const LOCK_CYCLES: usize = 20;

/// PIN pad key (4x3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinKey {
    Digit(u8),
    /// bottom-left slot (empty on classic pads; here "backspace" side
    /// is separate). 4x3 = 9 digits + 0 + two function keys.
    Blank,
    Zero,
    Backspace,
}

/// Classic 4x3 keypad layout (digits 1-9, blank, 0, backspace).
pub const PIN_PAD: [PinKey; 12] = [
    PinKey::Digit(1),
    PinKey::Digit(2),
    PinKey::Digit(3),
    PinKey::Digit(4),
    PinKey::Digit(5),
    PinKey::Digit(6),
    PinKey::Digit(7),
    PinKey::Digit(8),
    PinKey::Digit(9),
    PinKey::Blank,
    PinKey::Zero,
    PinKey::Backspace,
];

/// PIN verification. **External PAM** (`pam_unix`, optional `fprintd`);
/// shell never fakes auth. Tests use a fixed verifier.
pub trait PinVerifier {
    fn verify(&self, pin: &str) -> bool;
}

/// Fixed test verifier (not production).
pub struct FixedPinVerifier<'a>(pub &'a str);

impl PinVerifier for FixedPinVerifier<'_> {
    fn verify(&self, pin: &str) -> bool {
        pin == self.0
    }
}

/// Lock state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LockState {
    #[default]
    Locked,
    /// Unlock swipe in progress (`progress` 0..1).
    Unlocking,
    Unlocked,
}

/// Result of a PIN attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinResult {
    /// Correct; unlock.
    Accepted,
    /// Wrong PIN rejected; shake; remains locked; buffer cleared.
    Rejected,
}

/// Portable lock model.
#[derive(Debug, Clone)]
pub struct Lock {
    state: LockState,
    /// Typed PIN buffer.
    buffer: String,
    /// Unlock swipe progress 0..1 (drives blur-in + clock lift).
    unlock_progress: f64,
    /// Notification stacks shown (≤ [`MAX_NOTIFICATION_STACKS`]).
    stacks: usize,
    /// Reduced motion (no shake; red text only).
    reduced_motion: bool,
    /// count of wrong attempts (for tests/UX; PAM enforces lockout).
    failed_attempts: u32,
}

impl Default for Lock {
    fn default() -> Self {
        Self {
            state: LockState::Locked,
            buffer: String::new(),
            unlock_progress: 0.0,
            stacks: 0,
            reduced_motion: false,
            failed_attempts: 0,
        }
    }
}

impl Lock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn state(&self) -> LockState {
        self.state
    }

    pub fn is_locked(&self) -> bool {
        self.state != LockState::Unlocked
    }

    pub fn unlock_progress(&self) -> f64 {
        self.unlock_progress
    }

    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    pub fn stacks(&self) -> usize {
        self.stacks
    }

    pub fn set_stacks(&mut self, n: usize) {
        self.stacks = n.min(MAX_NOTIFICATION_STACKS);
    }

    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn set_reduced_motion(&mut self, v: bool) {
        self.reduced_motion = v;
    }

    pub fn failed_attempts(&self) -> u32 {
        self.failed_attempts
    }

    /// Whether to run shake animation (reduced motion → red text only).
    pub fn shake_on_wrong_pin(&self) -> bool {
        !self.reduced_motion
    }

    /// Home-bar swipe-up unlock progress 0..1. `progress` drives
    /// wallpaper blur-in + clock lift; at 1.0 (without PIN requirement)
    /// unlocks. PIN-protected locks go [`LockState::Unlocking`] → PIN.
    pub fn set_unlock_progress(&mut self, p: f64) {
        self.unlock_progress = p.clamp(0.0, 1.0);
        if self.state == LockState::Locked && self.unlock_progress > 0.0 {
            self.state = LockState::Unlocking;
        }
    }

    pub fn reset_unlock(&mut self) {
        self.unlock_progress = 0.0;
        if self.state == LockState::Unlocking {
            self.state = LockState::Locked;
        }
    }

    /// Lock (any output; one lock surface per output external).
    pub fn lock(&mut self) {
        self.state = LockState::Locked;
        self.buffer.clear();
        self.unlock_progress = 0.0;
    }

    /// Unlock (after PIN accepted or no-PIN swipe-up).
    pub fn unlock(&mut self) {
        self.state = LockState::Unlocked;
        self.buffer.clear();
        self.unlock_progress = 1.0;
        self.failed_attempts = 0;
    }

    /// Press a PIN key. Returns `true` when the buffer changed.
    pub fn press(&mut self, key: PinKey) -> bool {
        match key {
            PinKey::Digit(d) => {
                self.buffer.push((b'0' + d) as char);
                true
            }
            PinKey::Zero => {
                self.buffer.push('0');
                true
            }
            PinKey::Backspace => self.buffer.pop().is_some(),
            PinKey::Blank => false,
        }
    }

    /// Attempt verification with `verifier`. Wrong PIN **rejected**;
    /// buffer cleared; stays locked. Correct → [`unlock`].
    pub fn attempt_pin<V: PinVerifier>(&mut self, verifier: &V) -> PinResult {
        if verifier.verify(&self.buffer) {
            self.unlock();
            PinResult::Accepted
        } else {
            self.failed_attempts += 1;
            self.buffer.clear();
            PinResult::Rejected
        }
    }

    /// Convenience full attempt for a raw PIN string.
    pub fn attempt_pin_str<V: PinVerifier>(&mut self, pin: &str, verifier: &V) -> PinResult {
        self.buffer.clear();
        self.buffer.push_str(pin);
        self.attempt_pin(verifier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_design() {
        assert_eq!(DATE_TOP_PX, 64.0);
        assert_eq!(HERO_CLOCK_PX, 88.0);
        assert_eq!(MAX_NOTIFICATION_STACKS, 3);
        assert_eq!(PILL_PX, 50.0);
        assert_eq!(LONG_PRESS_MS, 250);
        assert_eq!(PIN_KEY_PX, 78.0);
        assert_eq!((PIN_COLS, PIN_ROWS), (3, 4));
        assert_eq!(SHAKE_CYCLES, 3);
        assert_eq!(SHAKE_AMPLITUDE_PX, 8.0);
        assert_eq!(SHAKE_SPRING, SpringParams::new(0.25, 0.3));
        assert_eq!(WAKE_LATENCY_BUDGET_MS, 100);
        assert_eq!(PIN_PAD.len(), 12);
    }

    #[test]
    fn pin_pad_layout() {
        assert_eq!(PIN_PAD[0], PinKey::Digit(1));
        assert_eq!(PIN_PAD[8], PinKey::Digit(9));
        assert_eq!(PIN_PAD[10], PinKey::Zero);
        assert_eq!(PIN_PAD[11], PinKey::Backspace);
        assert_eq!(PIN_PAD[9], PinKey::Blank);
    }

    #[test]
    fn wrong_pin_rejected() {
        let v = FixedPinVerifier("1234");
        let mut l = Lock::new();
        for k in [
            PinKey::Digit(9),
            PinKey::Digit(9),
            PinKey::Digit(9),
            PinKey::Digit(9),
        ] {
            l.press(k);
        }
        assert_eq!(l.attempt_pin(&v), PinResult::Rejected);
        assert!(l.is_locked());
        assert_eq!(l.buffer(), ""); // cleared
        assert_eq!(l.failed_attempts(), 1);
        // shake only when not reduced motion
        assert!(l.shake_on_wrong_pin());
        l.set_reduced_motion(true);
        assert!(!l.shake_on_wrong_pin());
    }

    #[test]
    fn correct_pin_unlocks() {
        let v = FixedPinVerifier("1234");
        let mut l = Lock::new();
        assert_eq!(l.attempt_pin_str("1234", &v), PinResult::Accepted);
        assert_eq!(l.state(), LockState::Unlocked);
        assert!(!l.is_locked());
    }

    #[test]
    fn lock_unlock_20_cycles() {
        // GM4 acceptance model: lock/unlock 20 cycles.
        let v = FixedPinVerifier("0000");
        let mut l = Lock::new();
        for _ in 0..LOCK_CYCLES {
            l.lock();
            assert!(l.is_locked());
            // swipe-up progress then PIN
            l.set_unlock_progress(1.0);
            assert_eq!(l.attempt_pin_str("0000", &v), PinResult::Accepted);
            assert!(!l.is_locked());
        }
    }

    #[test]
    fn press_backspace() {
        let mut l = Lock::new();
        l.press(PinKey::Digit(1));
        l.press(PinKey::Digit(2));
        assert_eq!(l.buffer(), "12");
        assert!(l.press(PinKey::Backspace));
        assert_eq!(l.buffer(), "1");
        assert!(!l.press(PinKey::Blank));
        assert_eq!(l.buffer(), "1");
    }

    #[test]
    fn unlock_progress_drives_blur_and_lift() {
        let mut l = Lock::new();
        l.set_unlock_progress(0.5);
        assert_eq!(l.state(), LockState::Unlocking);
        assert_eq!(l.unlock_progress(), 0.5);
        l.set_unlock_progress(2.0); // clamp
        assert_eq!(l.unlock_progress(), 1.0);
        l.reset_unlock();
        assert_eq!(l.state(), LockState::Locked);
        assert_eq!(l.unlock_progress(), 0.0);
    }

    #[test]
    fn stacks_capped() {
        let mut l = Lock::new();
        l.set_stacks(10);
        assert_eq!(l.stacks(), MAX_NOTIFICATION_STACKS);
    }
}
