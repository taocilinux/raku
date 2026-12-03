//! Edge-back policy (design §4.3).
//!
//! Wayland has no "back" request. Left-edge swipes go **to the app**:
//! libadwaita `AdwNavigationView` and GTK do their own swipe-back. Apps
//! flagged `X-Glaze-EdgeBack=key` in a Taoci override instead get a
//! compositor swipe that sends `KEY_BACK` via `zwp_virtual_keyboard_v1`.
//! **No global back intercept.**
//!
//! Portable model of the policy; the gesture emission and key injection
//! happen in `glaze-compositor` (external; see
//! `docs/external/gm3-navigation.md`).

use crate::desktop::AppEntry;

/// Screen edge a swipe starts from. Only [`Edge::Left`] can become a
/// back gesture (§4.3); right edge has no policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    Left,
    Right,
}

/// `X-Glaze-*` key carrying the edge-back mode (§4.3).
pub const X_GLAZE_EDGE_BACK_KEY: &str = "EdgeBack";
/// `X-Glaze-EdgeBack=key` value (§4.3).
pub const X_GLAZE_EDGE_BACK_VALUE_KEY: &str = "key";
/// Full desktop-entry key spelling.
pub const X_GLAZE_EDGE_BACK_DESKTOP_KEY: &str = "X-Glaze-EdgeBack";
/// Key code injected via `zwp_virtual_keyboard_v1` for [`EdgeBackMode::Key`].
pub const KEY_BACK: &str = "KEY_BACK";

/// How a left-edge swipe is delivered for an app (§4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EdgeBackMode {
    /// Swipe goes to the app itself (its own swipe-back); shell does nothing.
    #[default]
    App,
    /// App has no own back; compositor sends `KEY_BACK`.
    Key,
}

/// What the shell/compositor does for a left-edge back swipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeBackAction {
    /// Deliver the gesture to the app; no global back intercept.
    PassToApp,
    /// Inject `KEY_BACK` via `zwp_virtual_keyboard_v1`.
    SendKeyBack,
}

/// Edge-back mode for a desktop entry: `X-Glaze-EdgeBack=key` →
/// [`EdgeBackMode::Key`], everything else → [`EdgeBackMode::App`].
pub fn edge_back_mode(entry: &AppEntry) -> EdgeBackMode {
    match entry.x_glaze.get(X_GLAZE_EDGE_BACK_KEY).map(String::as_str) {
        Some(v) if v.trim().eq_ignore_ascii_case(X_GLAZE_EDGE_BACK_VALUE_KEY) => EdgeBackMode::Key,
        _ => EdgeBackMode::App,
    }
}

/// Action for a left-edge back swipe given the app's mode.
pub fn edge_back_action(mode: EdgeBackMode) -> EdgeBackAction {
    match mode {
        EdgeBackMode::App => EdgeBackAction::PassToApp,
        EdgeBackMode::Key => EdgeBackAction::SendKeyBack,
    }
}

/// Whether `edge` can produce a back gesture at all (§4.3: left only).
pub fn edge_back_edge(edge: Edge) -> bool {
    matches!(edge, Edge::Left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry_with(x_glaze: &[(&str, &str)]) -> AppEntry {
        let mut e = AppEntry {
            id: "test".into(),
            path: Default::default(),
            name: "Test".into(),
            generic_name: String::new(),
            comment: String::new(),
            icon: None,
            exec: String::new(),
            categories: Vec::new(),
            keywords: Vec::new(),
            only_show_in: Vec::new(),
            not_show_in: Vec::new(),
            dbus_activatable: false,
            terminal: false,
            startup_wm_class: None,
            splash_color: None,
            desktop_only: false,
            x_glaze: Default::default(),
        };
        for (k, v) in x_glaze {
            e.x_glaze.insert((*k).to_string(), (*v).to_string());
        }
        e
    }

    #[test]
    fn default_is_app_pass_through() {
        let e = entry_with(&[]);
        assert_eq!(edge_back_mode(&e), EdgeBackMode::App);
        assert_eq!(
            edge_back_action(edge_back_mode(&e)),
            EdgeBackAction::PassToApp
        );
    }

    #[test]
    fn x_glaze_edge_back_key_selects_key_mode() {
        let e = entry_with(&[(X_GLAZE_EDGE_BACK_KEY, "key")]);
        assert_eq!(edge_back_mode(&e), EdgeBackMode::Key);
        assert_eq!(
            edge_back_action(edge_back_mode(&e)),
            EdgeBackAction::SendKeyBack
        );
        // case-insensitive value, whitespace tolerated
        let e2 = entry_with(&[(X_GLAZE_EDGE_BACK_KEY, " Key ")]);
        assert_eq!(edge_back_mode(&e2), EdgeBackMode::Key);
        // unknown values fall back to app
        let e3 = entry_with(&[(X_GLAZE_EDGE_BACK_KEY, "yes")]);
        assert_eq!(edge_back_mode(&e3), EdgeBackMode::App);
    }

    #[test]
    fn only_left_edge_is_back() {
        assert!(edge_back_edge(Edge::Left));
        assert!(!edge_back_edge(Edge::Right));
        assert_eq!(KEY_BACK, "KEY_BACK");
        assert_eq!(X_GLAZE_EDGE_BACK_DESKTOP_KEY, "X-Glaze-EdgeBack");
    }
}
