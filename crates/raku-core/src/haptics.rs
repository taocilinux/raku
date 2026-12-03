//! Haptic hooks (design §5.2).
//!
//! `raku-core` only names the events; the shell forwards them on a
//! non-blocking channel to a feedbackd D-Bus worker
//! (`org.sigxcpu.Feedback.TriggerFeedback`, Taoci feedback theme). Events fire
//! on threshold crossings (gesture commit, slider detents, page scrub,
//! edit-mode enter), never per frame. Off in silent mode or Settings.
//! `pub enum Haptic { ... }` mirrors `raku-core::haptics::Haptic`.

/// Haptic event kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Haptic {
    /// Slider detents, page scrub, keyboard.
    Selection,
    Light,
    /// Edit-mode enter (medium), ...
    Medium,
    Heavy,
    /// Gesture commit / snap.
    Snap,
    Success,
    Warning,
    Error,
}

impl Haptic {
    /// Stable snake-case name for the feedbackd event (`name` field).
    /// Event names are owned by the Taoci feedback theme `taoci.json`; this is
    /// the raku side key (design marks exact feedbackd names "(verify)").
    pub const fn event_name(self) -> &'static str {
        match self {
            Haptic::Selection => "selection",
            Haptic::Light => "light",
            Haptic::Medium => "medium",
            Haptic::Heavy => "heavy",
            Haptic::Snap => "snap",
            Haptic::Success => "success",
            Haptic::Warning => "warning",
            Haptic::Error => "error",
        }
    }

    /// Every event, stable order.
    pub const ALL: [Haptic; 8] = [
        Haptic::Selection,
        Haptic::Light,
        Haptic::Medium,
        Haptic::Heavy,
        Haptic::Snap,
        Haptic::Success,
        Haptic::Warning,
        Haptic::Error,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_unique_and_stable() {
        let mut seen = std::collections::HashSet::new();
        for h in Haptic::ALL {
            assert!(seen.insert(h.event_name()));
        }
        assert_eq!(Haptic::Medium.event_name(), "medium");
        assert_eq!(Haptic::ALL.len(), 8);
    }
}
