//! Raku shell library.
//!
//! Portable shell state lives in `raku-core`; this crate binds it to the
//! GTK4 + gtk4-layer-shell view layer (feature `gtk`, off by default) and
//! provides launch glue. Everything testable without GTK is tested in
//! `raku-core`.

pub mod launch;

#[cfg(feature = "gtk")]
pub mod gtk_app;

/// Re-exports for the shell binary.
pub use launch::{Launch, LaunchOutcome};
