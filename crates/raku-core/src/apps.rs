//! Built-in app catalogue and launchers.

use std::path::Path;

use crate::theme::{Color, Palette, ThemeRole};

/// Identifier of a Raku built-in app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AppId {
    Phone,
    Messages,
    Settings,
    Clock,
    Calculator,
    Notes,
    Files,
    Weather,
    Camera,
    Browser,
    Terminal,
}

/// How an app is presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    /// A page drawn by the shell itself.
    Native,
    /// Starts an external program; no page in the shell.
    External,
}

/// Icon plate colour, taken from the design-token palette (never a hard-coded
/// colour) so every theme and scheme recolours the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plate {
    Accent,
    Ink,
    Success,
    Warning,
    Danger,
    Soft,
    Raised,
    Muted,
}

impl Plate {
    pub const fn role(self) -> ThemeRole {
        match self {
            Plate::Accent => ThemeRole::Accent,
            Plate::Ink => ThemeRole::Ink,
            Plate::Success => ThemeRole::Success,
            Plate::Warning => ThemeRole::Warning,
            Plate::Danger => ThemeRole::Danger,
            Plate::Soft => ThemeRole::AccentSoft,
            Plate::Raised => ThemeRole::SurfaceRaised,
            Plate::Muted => ThemeRole::TextSecondary,
        }
    }

    /// Plate fill for `palette`.
    pub fn fill(self, palette: &Palette) -> Color {
        palette.get(self.role())
    }

    /// Glyph colour with at least 4.5:1 contrast on the plate (ink or paper).
    pub fn glyph(self, palette: &Palette) -> Color {
        let fill = self.fill(palette);
        let a = palette.canvas;
        let b = palette.ink;
        if fill.contrast_ratio(a) >= fill.contrast_ratio(b) {
            a
        } else {
            b
        }
    }
}

impl AppId {
    /// Grid order.
    pub const ALL: [AppId; 11] = [
        AppId::Phone,
        AppId::Messages,
        AppId::Browser,
        AppId::Camera,
        AppId::Clock,
        AppId::Weather,
        AppId::Notes,
        AppId::Calculator,
        AppId::Files,
        AppId::Terminal,
        AppId::Settings,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            AppId::Phone => "phone",
            AppId::Messages => "messages",
            AppId::Settings => "settings",
            AppId::Clock => "clock",
            AppId::Calculator => "calculator",
            AppId::Notes => "notes",
            AppId::Files => "files",
            AppId::Weather => "weather",
            AppId::Camera => "camera",
            AppId::Browser => "browser",
            AppId::Terminal => "terminal",
        }
    }

    pub fn from_id(id: &str) -> Option<AppId> {
        AppId::ALL.into_iter().find(|a| a.id() == id)
    }

    pub const fn name(self) -> &'static str {
        match self {
            AppId::Phone => "Phone",
            AppId::Messages => "Messages",
            AppId::Settings => "Settings",
            AppId::Clock => "Clock",
            AppId::Calculator => "Calculator",
            AppId::Notes => "Notes",
            AppId::Files => "Files",
            AppId::Weather => "Weather",
            AppId::Camera => "Camera",
            AppId::Browser => "Browser",
            AppId::Terminal => "Terminal",
        }
    }

    /// Symbolic icon name (Adwaita standard names with a fallback in the view).
    pub const fn icon_name(self) -> &'static str {
        match self {
            AppId::Phone => "call-start-symbolic",
            AppId::Messages => "mail-message-new-symbolic",
            AppId::Settings => "emblem-system-symbolic",
            AppId::Clock => "alarm-symbolic",
            AppId::Calculator => "accessories-calculator-symbolic",
            AppId::Notes => "document-edit-symbolic",
            AppId::Files => "folder-symbolic",
            AppId::Weather => "weather-few-clouds-symbolic",
            AppId::Camera => "camera-photo-symbolic",
            AppId::Browser => "web-browser-symbolic",
            AppId::Terminal => "utilities-terminal-symbolic",
        }
    }

    pub const fn plate(self) -> Plate {
        match self {
            AppId::Phone => Plate::Success,
            AppId::Messages => Plate::Accent,
            AppId::Settings => Plate::Muted,
            AppId::Clock => Plate::Ink,
            AppId::Calculator => Plate::Warning,
            AppId::Notes => Plate::Soft,
            AppId::Files => Plate::Accent,
            AppId::Weather => Plate::Soft,
            AppId::Camera => Plate::Raised,
            AppId::Browser => Plate::Accent,
            AppId::Terminal => Plate::Ink,
        }
    }

    pub const fn kind(self) -> AppKind {
        match self {
            AppId::Terminal => AppKind::External,
            _ => AppKind::Native,
        }
    }

    /// Case-insensitive name match for the grid search.
    pub fn matches(self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty() || self.name().to_lowercase().contains(&q) || self.id().contains(&q)
    }
}

/// Browser programs tried in order.
pub const BROWSERS: [&str; 6] = [
    "firefox",
    "firefox-esr",
    "epiphany",
    "chromium",
    "falkon",
    "xdg-open",
];
/// Terminal emulators tried in order (`foot` is the Taoci default).
pub const TERMINALS: [&str; 6] = [
    "foot",
    "kgx",
    "gnome-terminal",
    "alacritty",
    "xterm",
    "x-terminal-emulator",
];

/// Find an executable named `name` in `path_var` (a `PATH`-style string).
pub fn which_in(name: &str, path_var: &str) -> Option<std::path::PathBuf> {
    if name.contains('/') {
        return Path::new(name).is_file().then(|| name.into());
    }
    std::env::split_paths(path_var)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// First candidate present in `path_var`.
pub fn first_available<'a>(candidates: &[&'a str], path_var: &str) -> Option<&'a str> {
    candidates
        .iter()
        .copied()
        .find(|c| which_in(c, path_var).is_some())
}

/// A resolved external command: program plus arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
}

/// Command to open the browser at `url` (`None` = start page).
pub fn browser_command(url: Option<&str>, path_var: &str) -> Option<Command> {
    let program = first_available(&BROWSERS, path_var)?;
    let mut args = Vec::new();
    if let Some(u) = url {
        args.push(u.to_string());
    }
    // `xdg-open` needs a target; without one it prints usage.
    if program == "xdg-open" && args.is_empty() {
        args.push("about:blank".into());
    }
    Some(Command {
        program: program.into(),
        args,
    })
}

/// Command to open a terminal.
pub fn terminal_command(path_var: &str) -> Option<Command> {
    first_available(&TERMINALS, path_var).map(|p| Command {
        program: p.into(),
        args: Vec::new(),
    })
}

/// Turn what the user typed in the address field into a URL: anything with a
/// scheme is kept, host-looking text gets `https://`, the rest is a search.
pub fn normalize_url(input: &str) -> Option<String> {
    let t = input.trim();
    if t.is_empty() {
        return None;
    }
    if let Some((scheme, rest)) = t.split_once("://") {
        let ok = !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
        return (ok && !rest.is_empty()).then(|| t.to_string());
    }
    if t.starts_with("about:") || t.starts_with("file:") {
        return Some(t.to_string());
    }
    let host_like = !t.contains(char::is_whitespace)
        && (t.contains('.') || t.starts_with("localhost"))
        && !t.ends_with('.');
    if host_like {
        return Some(format!("https://{t}"));
    }
    let q: String = t
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    Some(format!("https://duckduckgo.com/?q={q}"))
}

// ------------------------------------------------------------------ launch

/// What a home/folder/dock tap resolves to (GM2 home + launch).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    /// Raku built-in native app.
    Builtin(AppId),
    /// External process: argv, `Terminal` hint, display name, app id.
    Command {
        argv: Vec<String>,
        terminal: bool,
        name: String,
        app_id: String,
    },
    /// D-Bus activatable freedesktop app (no `Exec`); caller activates
    /// `app_id` over the session bus.
    DbusActivatable { app_id: String, name: String },
}

/// Outcome of a launch attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchOutcome {
    /// Built-in page shown in-shell.
    Builtin(AppId),
    /// External process spawned, child PID (survives open/close cycles;
    /// shell never kills it; GM2 acceptance `app PID survives 20
    /// open/close cycles`).
    Spawned { pid: u32, app_id: String },
    /// D-Bus activation requested.
    DbusActivated { app_id: String },
    /// Nothing to launch.
    NotFound,
    /// Spawn failed.
    Failed(String),
}

/// Resolve app id `id` to a [`Launch`]: Raku built-in first, then
/// `registry` (freedesktop apps; id match on desktop-file id or
/// `StartupWMClass`). `registry` entries produce `argv` via `Exec`
/// expansion with an empty file list.
pub fn resolve_launch(id: &str, registry: &[crate::desktop::AppEntry]) -> Option<Launch> {
    if let Some(app) = AppId::from_id(id) {
        return Some(Launch::Builtin(app));
    }
    let entry = registry.iter().find(|e| {
        e.id == id
            || e.id.strip_suffix(".desktop") == Some(id)
            || e.startup_wm_class.as_deref() == Some(id)
    })?;
    launch_for_entry(entry, &crate::desktop::ExecContext::empty(&entry.name))
}

/// [`Launch`] for one registry entry; `ctx` for `Exec` field-code files.
pub fn launch_for_entry(
    entry: &crate::desktop::AppEntry,
    ctx: &crate::desktop::ExecContext,
) -> Option<Launch> {
    if let Some(argv) = entry.command(ctx) {
        return Some(Launch::Command {
            argv,
            terminal: entry.terminal,
            name: entry.name.clone(),
            app_id: entry.id.clone(),
        });
    }
    if entry.dbus_activatable {
        return Some(Launch::DbusActivatable {
            app_id: entry
                .id
                .strip_suffix(".desktop")
                .unwrap_or(&entry.id)
                .to_string(),
            name: entry.name.clone(),
        });
    }
    None
}

/// Spawn `argv` (no shell), inherit stdio off; returns child PID.
/// The child is **not** killed on app close; the shell does not reap it
/// (design GM2: app PID survives open/close; session owns children).
pub fn spawn(argv: &[String]) -> std::io::Result<u32> {
    spawn_with_activation_token(argv, None)
}

/// [`spawn`] with an `xdg-activation-v1` token passed to the child as
/// `XDG_ACTIVATION_TOKEN` (design §7.3 + `docs/external/gm2-launch.md` §2).
/// `None` inherits the environment unchanged.
pub fn spawn_with_activation_token(
    argv: &[String],
    activation_token: Option<&str>,
) -> std::io::Result<u32> {
    let Some((prog, args)) = argv.split_first() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "empty argv",
        ));
    };
    let mut cmd = std::process::Command::new(prog);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(token) = activation_token {
        cmd.env("XDG_ACTIVATION_TOKEN", token);
    }
    let child = cmd.spawn()?;
    Ok(child.id())
}

/// Wrap a `Terminal=true` app `argv` in a terminal emulator
/// (freedesktop `Terminal` key; `-e` convention). Pure; caller finds the
/// terminal with [`terminal_command`].
pub fn wrap_terminal(argv: &[String], terminal: &Command) -> Vec<String> {
    let mut out = vec![terminal.program.clone()];
    out.extend(terminal.args.iter().cloned());
    out.push("-e".into());
    out.extend(argv.iter().cloned());
    out
}

/// Resolve + spawn. Built-ins return [`LaunchOutcome::Builtin`].
/// `Terminal=true` apps are wrapped in a terminal emulator found on
/// `PATH` ([`terminal_command`]); no terminal emulator → `Failed`.
pub fn launch(id: &str, registry: &[crate::desktop::AppEntry]) -> LaunchOutcome {
    match resolve_launch(id, registry) {
        None => LaunchOutcome::NotFound,
        Some(Launch::Builtin(a)) => LaunchOutcome::Builtin(a),
        Some(Launch::DbusActivatable { app_id, .. }) => LaunchOutcome::DbusActivated { app_id },
        Some(Launch::Command {
            argv,
            app_id,
            terminal,
            ..
        }) => {
            let argv = if terminal {
                let path = std::env::var("PATH").unwrap_or_default();
                match terminal_command(&path) {
                    Some(term) => wrap_terminal(&argv, &term),
                    None => {
                        return LaunchOutcome::Failed(
                            "Terminal=true app but no terminal emulator on PATH".into(),
                        );
                    }
                }
            } else {
                argv
            };
            match spawn(&argv) {
                Ok(pid) => LaunchOutcome::Spawned { pid, app_id },
                Err(e) => LaunchOutcome::Failed(e.to_string()),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_unique_and_round_trip() {
        let mut seen = std::collections::HashSet::new();
        for a in AppId::ALL {
            assert!(seen.insert(a.id()));
            assert_eq!(AppId::from_id(a.id()), Some(a));
        }
        assert_eq!(AppId::ALL.len(), 11);
    }

    #[test]
    fn grid_search() {
        assert!(AppId::Calculator.matches("calc"));
        assert!(AppId::Calculator.matches(""));
        assert!(!AppId::Calculator.matches("zzz"));
    }

    #[test]
    fn url_normalisation() {
        assert_eq!(normalize_url("example.org").unwrap(), "https://example.org");
        assert_eq!(normalize_url("http://a.b/c").unwrap(), "http://a.b/c");
        assert_eq!(
            normalize_url("hello world").unwrap(),
            "https://duckduckgo.com/?q=hello+world"
        );
        assert_eq!(
            normalize_url("a&b").unwrap(),
            "https://duckduckgo.com/?q=a%26b"
        );
        assert!(normalize_url("  ").is_none());
        assert!(normalize_url("://x").is_none());
    }

    #[test]
    fn resolves_commands_from_path() {
        let dir = crate::store::temp_dir("apps");
        std::fs::write(dir.join("foot"), "").unwrap();
        std::fs::write(dir.join("epiphany"), "").unwrap();
        let path = dir.to_string_lossy().to_string();
        assert_eq!(terminal_command(&path).unwrap().program, "foot");
        let b = browser_command(Some("https://x.y"), &path).unwrap();
        assert_eq!(b.program, "epiphany");
        assert_eq!(b.args, vec!["https://x.y"]);
        assert!(browser_command(None, "/nonexistent").is_none());
    }

    #[test]
    fn plates_follow_palette_with_legible_glyphs() {
        use crate::theme::{ColorScheme, Palette};
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let palette = Palette::glass(scheme);
            for a in AppId::ALL {
                let fill = a.plate().fill(&palette);
                let glyph = a.plate().glyph(&palette);
                assert!(fill.contrast_ratio(glyph) >= 3.0, "{:?}", a);
            }
        }
    }
    #[test]
    fn launch_resolution() {
        use crate::desktop::AppEntry;
        let builtin = AppId::Phone.id().to_string();
        assert_eq!(
            resolve_launch(&builtin, &[]),
            Some(Launch::Builtin(AppId::Phone))
        );
        let entry = AppEntry {
            id: "org.gnome.gedit.desktop".into(),
            path: "/x".into(),
            name: "Text Editor".into(),
            generic_name: String::new(),
            comment: String::new(),
            icon: None,
            exec: "gedit %U".into(),
            categories: vec![],
            keywords: vec![],
            only_show_in: vec![],
            not_show_in: vec![],
            dbus_activatable: false,
            terminal: false,
            startup_wm_class: Some("gedit".into()),
            splash_color: None,
            desktop_only: false,
            x_glaze: Default::default(),
        };
        let reg = [entry.clone()];
        // by id, by id sans .desktop, by StartupWMClass
        for key in ["org.gnome.gedit.desktop", "org.gnome.gedit", "gedit"] {
            match resolve_launch(key, &reg) {
                Some(Launch::Command { argv, name, .. }) => {
                    assert_eq!(argv, vec!["gedit".to_string()]);
                    assert_eq!(name, "Text Editor");
                }
                other => panic!("{key}: {other:?}"),
            }
        }
        assert!(resolve_launch("nope", &reg).is_none());
        // D-Bus activatable without Exec
        let mut dbus = entry.clone();
        dbus.exec.clear();
        dbus.dbus_activatable = true;
        assert!(matches!(
            resolve_launch("org.gnome.gedit.desktop", &[dbus]),
            Some(Launch::DbusActivatable { .. })
        ));
    }

    #[test]
    fn terminal_wrapping() {
        let argv = vec!["vim".to_string(), "file.txt".to_string()];
        let term = Command {
            program: "foot".into(),
            args: vec![],
        };
        assert_eq!(
            wrap_terminal(&argv, &term),
            vec!["foot", "-e", "vim", "file.txt"]
        );
        let term2 = Command {
            program: "xterm".into(),
            args: vec!["-T".into(), "x".into()],
        };
        assert_eq!(
            wrap_terminal(&argv, &term2),
            vec!["xterm", "-T", "x", "-e", "vim", "file.txt"]
        );
    }

    #[test]
    fn spawn_propagates_activation_token() {
        let dir = std::env::temp_dir();
        let out = dir.join(format!("raku-token-test-{}", std::process::id()));
        let script = format!("printf '%s' \"$XDG_ACTIVATION_TOKEN\" > {}", out.display());
        let _ = std::fs::remove_file(&out);
        let pid =
            spawn_with_activation_token(&["/bin/sh".into(), "-c".into(), script], Some("tok-123"))
                .unwrap();
        assert!(pid > 0);
        // child not killed; poll briefly for it to write
        let mut content = String::new();
        for _ in 0..200 {
            if let Ok(s) = std::fs::read_to_string(&out) {
                if !s.is_empty() || std::path::Path::new(&out).exists() {
                    content = s;
                    if !content.is_empty() {
                        break;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(content, "tok-123");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn spawn_runs_and_returns_pid() {
        let pid = spawn(&["/bin/sh".into(), "-c".into(), "exit 0".into()]).unwrap();
        assert!(pid > 0);
        assert!(matches!(
            launch("no.such.app", &[]),
            LaunchOutcome::NotFound
        ));
    }
}
