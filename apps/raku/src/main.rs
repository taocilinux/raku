//! Raku shell binary.
//!
//! With `--features gtk`: full GTK4 + gtk4-layer-shell home (GM2). Without:
//! portable-only build; prints a note. On hosts without GTK4 /
//! gtk4-layer-shell use `cargo build -p raku` (feature off) — the whole
//! workspace still builds and tests.

fn main() {
    #[cfg(feature = "gtk")]
    {
        raku::gtk_app::run();
    }
    #[cfg(not(feature = "gtk"))]
    {
        eprintln!(
            "raku: built without GTK. Rebuild with `--features gtk` on a host \
             with GTK4 + gtk4-layer-shell (pkg-config gtk4, gtk4-layer-shell-0) \
             to run the shell. Portable logic is tested in raku-core."
        );
        std::process::exit(0);
    }
}
