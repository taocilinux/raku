//! Freedesktop desktop-entry parsing + application registry (design §2.3, §7.1).
//!
//! Portable: parsing is pure; scanning takes directories; nothing here calls
//! into GTK or GIO. The shell uses this to enumerate installed apps, feed
//! [`crate::shelf`] categorisation, and build launch commands.
//!
//! Reference: <https://specifications.freedesktop.org/desktop-entry-spec/latest/>
//! and the `Exec` key field codes in the same spec.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `Type=` of a desktop entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EntryType {
    /// Launchable application (default).
    #[default]
    Application,
    /// Link to a URL / file.
    Link,
    /// A directory (menu structure); not launchable.
    Directory,
    /// Unknown type; not launchable.
    Other,
}

/// One parsed `[Desktop Entry]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DesktopEntry {
    /// Desktop-file id (e.g. `org.gnome.TextEditor.desktop`), when scanned.
    pub id: String,
    /// Path the entry was read from, when scanned.
    pub path: Option<PathBuf>,
    pub entry_type: EntryType,
    /// `Name` (unlocalised).
    pub name: String,
    /// Localised names keyed by locale (`Name[xx]`).
    pub name_localized: BTreeMap<String, String>,
    /// `GenericName`.
    pub generic_name: String,
    /// `Comment`.
    pub comment: String,
    /// `Exec` template (field codes not yet expanded).
    pub exec: String,
    /// `TryExec`.
    pub try_exec: Option<String>,
    /// `Icon` (theme name or absolute path).
    pub icon: Option<String>,
    /// `Categories` (`;`-separated list, trailing `;` stripped).
    pub categories: Vec<String>,
    /// `Keywords`.
    pub keywords: Vec<String>,
    /// `MimeType`.
    pub mime_types: Vec<String>,
    /// `OnlyShowIn` desktop names.
    pub only_show_in: Vec<String>,
    /// `NotShowIn` desktop names.
    pub not_show_in: Vec<String>,
    /// `NoDisplay=true`.
    pub no_display: bool,
    /// `Hidden=true` (deleted entry; overrides lower-priority files).
    pub hidden: bool,
    /// `DBusActivatable=true`.
    pub dbus_activatable: bool,
    /// `Terminal=true` (run inside a terminal).
    pub terminal: bool,
    /// `StartupWMClass`.
    pub startup_wm_class: Option<String>,
    /// `X-Glaze-*` extension keys (name without the `X-Glaze-` prefix,
    /// e.g. `SplashColor`, `EdgeBack`, `Categories`).
    pub x_glaze: BTreeMap<String, String>,
    /// `X-Glaze-SplashColor` (design §5.4 splash).
    pub splash_color: Option<String>,
    /// Unknown / other keys preserved.
    pub extra: BTreeMap<String, String>,
}

/// Parse error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopError {
    /// No `[Desktop Entry]` group.
    MissingGroup,
    /// `Type=Application` entries need a non-empty `Name`.
    MissingName,
}

impl std::fmt::Display for DesktopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DesktopError::MissingGroup => write!(f, "no [Desktop Entry] group"),
            DesktopError::MissingName => write!(f, "missing Name"),
        }
    }
}

impl std::error::Error for DesktopError {}

fn parse_bool(v: &str) -> bool {
    v.trim().eq_ignore_ascii_case("true") || v.trim() == "1"
}

/// Split a `;`-separated list; strips a trailing empty element; honours `\;`.
fn parse_list(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = v.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&';') => {
                cur.push(';');
                chars.next();
            }
            ';' => {
                let t = cur.trim();
                if !t.is_empty() {
                    out.push(t.to_string());
                }
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    let t = cur.trim();
    if !t.is_empty() {
        out.push(t.to_string());
    }
    out
}

/// Unescape desktop-entry string escapes (`\s \n \t \r \\`).
fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Parse `contents` of a `.desktop` file. Only `[Desktop Entry]` keys are
/// read; other groups are ignored. Lines starting with `#` are comments.
pub fn parse(contents: &str) -> Result<DesktopEntry, DesktopError> {
    let mut in_group = false;
    let mut seen_group = false;
    let mut kv: Vec<(String, String)> = Vec::new();
    for raw in contents.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_group = trimmed == "[Desktop Entry]";
            seen_group |= in_group;
            continue;
        }
        if !in_group {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            kv.push((k.trim().to_string(), v.to_string()));
        }
    }
    if !seen_group {
        return Err(DesktopError::MissingGroup);
    }
    let mut e = DesktopEntry::default();
    for (k, v) in kv {
        let v = v.trim_end();
        // locale keys: `Name[xx]`, `Name[xx_YY]`, `Name[xx.UTF-8]`, `Name[xx@mod]`.
        if let Some((base, locale)) = k.split_once('[')
            && let Some(locale) = locale.strip_suffix(']')
        {
            if base == "Name" {
                e.name_localized.insert(locale.to_string(), unescape(v));
            } else {
                e.extra.insert(k.clone(), unescape(v));
            }
            continue;
        }
        match k.as_str() {
            "Type" => {
                e.entry_type = match v.trim() {
                    "Application" => EntryType::Application,
                    "Link" => EntryType::Link,
                    "Directory" => EntryType::Directory,
                    _ => EntryType::Other,
                }
            }
            "Name" => e.name = unescape(v),
            "GenericName" => e.generic_name = unescape(v),
            "Comment" => e.comment = unescape(v),
            "Exec" => e.exec = v.trim().to_string(),
            "TryExec" => e.try_exec = Some(unescape(v)).filter(|s| !s.is_empty()),
            "Icon" => e.icon = Some(unescape(v)).filter(|s| !s.is_empty()),
            "Categories" => e.categories = parse_list(v),
            "Keywords" => e.keywords = parse_list(v),
            "MimeType" => e.mime_types = parse_list(v),
            "OnlyShowIn" => e.only_show_in = parse_list(v),
            "NotShowIn" => e.not_show_in = parse_list(v),
            "NoDisplay" => e.no_display = parse_bool(v),
            "Hidden" => e.hidden = parse_bool(v),
            "DBusActivatable" => e.dbus_activatable = parse_bool(v),
            "Terminal" => e.terminal = parse_bool(v),
            "StartupWMClass" => e.startup_wm_class = Some(unescape(v)).filter(|s| !s.is_empty()),
            k if k.starts_with("X-Glaze-") => {
                let key = k.trim_start_matches("X-Glaze-").to_string();
                if key == "SplashColor" {
                    e.splash_color = Some(unescape(v)).filter(|s| !s.is_empty());
                }
                e.x_glaze.insert(key, unescape(v));
            }
            _ => {
                e.extra.insert(k.clone(), unescape(v));
            }
        }
    }
    if e.name.trim().is_empty() && e.entry_type == EntryType::Application {
        return Err(DesktopError::MissingName);
    }
    Ok(e)
}

impl DesktopEntry {
    /// Name for `locale` (e.g. `es`, `es_ES`, `pt_BR`); falls back through
    /// `lang_TERRITORY` -> `lang` -> unlocalised `Name`. Locale matching
    /// strips `.UTF-8` codeset and `@modifier` suffixes.
    pub fn name_for_locale(&self, locale: &str) -> &str {
        let norm = |s: &str| {
            let s = s.split(['.', '@']).next().unwrap_or(s);
            s.replace('-', "_")
        };
        let want = norm(locale);
        // exact match first
        if let Some(v) = self
            .name_localized
            .get(locale)
            .or_else(|| self.name_localized.get(&want))
        {
            return v;
        }
        // full `lang_TERRITORY`, then bare `lang`
        let lang = want.split('_').next().unwrap_or(&want);
        let mut best: Option<&String> = None;
        for (k, v) in &self.name_localized {
            let kn = norm(k);
            if kn == want {
                return v;
            }
            if kn == lang || kn.starts_with(&format!("{lang}_")) {
                best.get_or_insert(v);
            }
        }
        best.map(String::as_str).unwrap_or(&self.name)
    }

    /// `Type=Application`, not `NoDisplay`, not `Hidden`, `Exec` present (or
    /// D-Bus activatable), and passes `OnlyShowIn` / `NotShowIn` for
    /// `current_desktops` (e.g. `["Glaze", "Taoci"]`; empty list = show all).
    pub fn should_show(&self, current_desktops: &[String]) -> bool {
        if self.entry_type != EntryType::Application {
            return false;
        }
        if self.no_display || self.hidden {
            return false;
        }
        if self.exec.trim().is_empty() && !self.dbus_activatable {
            return false;
        }
        let matches = |list: &[String]| {
            list.iter()
                .any(|d| current_desktops.iter().any(|c| c.eq_ignore_ascii_case(d)))
        };
        if !self.only_show_in.is_empty() && !matches(&self.only_show_in) {
            return false;
        }
        if !current_desktops.is_empty() && matches(&self.not_show_in) {
            return false;
        }
        true
    }

    /// Freedesktop `TryExec` check: program found in `PATH` or an existing
    /// absolute path. `path_var` is a `PATH`-style string.
    pub fn try_exec_ok(&self, path_var: &str) -> bool {
        match &self.try_exec {
            None => true,
            Some(p) => crate::apps::which_in(p, path_var).is_some(),
        }
    }

    /// Shelf categories for this entry (`categories` -> [`crate::shelf::categorize`]).
    pub fn shelf_categories(&self) -> Vec<crate::shelf::Category> {
        crate::shelf::categorize(&self.categories)
    }

    /// Build a launchable command (see [`exec_argv`]).
    pub fn command(&self, ctx: &ExecContext) -> Option<Vec<String>> {
        if self.exec.trim().is_empty() {
            return None; // D-Bus activatable handled by caller
        }
        let argv = exec_argv(&self.exec, ctx);
        if argv.is_empty() { None } else { Some(argv) }
    }
}

/// Context for `Exec` field-code expansion.
#[derive(Debug, Clone, Default)]
pub struct ExecContext {
    /// `%f` / `%u` single file or URL (first of `files`).
    pub file: Option<String>,
    /// `%F` / `%U` full list.
    pub files: Vec<String>,
    /// `%i` icon name (expands to `--icon NAME`), `%c` display name,
    /// `%k` desktop-file path.
    pub icon: Option<String>,
    pub name: String,
    pub desktop_file: Option<String>,
}

impl ExecContext {
    /// Context with nothing passed.
    pub fn empty(name: &str) -> ExecContext {
        ExecContext {
            name: name.to_string(),
            ..Default::default()
        }
    }
}

/// Split an `Exec` template into argv (simple shell-like tokenising:
/// double quotes, single quotes, backslash escapes outside quotes), then
/// expand field codes.
///
/// Field codes (freedesktop Exec spec):
/// - `%f` single file path, `%F` list; `%u` single URL, `%U` list;
///   `%%` literal `%`; `%i` -> `--icon <icon>` (nothing when no icon);
///   `%c` -> localised name; `%k` -> desktop-file path;
/// - `%d %D %n %N %v %m` deprecated -> removed; unknown `%x` -> removed.
///
/// Field codes inside a word are replaced in place; `%F`/`%U` inside a
/// word expand to space-joined lists; a standalone `%F`/`%U`/`%f`/`%u`
/// token is replaced by the corresponding argv entries; `%i` is standalone
/// and expands to two entries.
pub fn exec_argv(exec: &str, ctx: &ExecContext) -> Vec<String> {
    let tokens = tokenize_exec(exec);
    let single = ctx.file.clone().or_else(|| ctx.files.first().cloned());
    let list: &[String] = if ctx.files.is_empty() {
        &[]
    } else {
        &ctx.files
    };
    let mut out: Vec<String> = Vec::new();
    for tok in tokens {
        // standalone list codes replace one token with N
        if tok == "%F" || tok == "%U" {
            let src = if list.is_empty() {
                single.as_slice()
            } else {
                list
            };
            out.extend(src.iter().cloned());
            continue;
        }
        if (tok == "%f" || tok == "%u") && single.is_none() {
            continue;
        }
        if tok == "%i" {
            if let Some(icon) = &ctx.icon {
                out.push("--icon".to_string());
                out.push(icon.clone());
            }
            continue;
        }
        let expanded = expand_codes(&tok, ctx, single.as_deref(), list);
        // a token that was only a removed/unknown code disappears
        if expanded.is_empty() {
            continue;
        }
        out.push(expanded);
    }
    out
}

fn expand_codes(tok: &str, ctx: &ExecContext, single: Option<&str>, list: &[String]) -> String {
    let mut out = String::new();
    let mut chars = tok.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('f') | Some('u') => {
                if let Some(f) = single {
                    out.push_str(f);
                }
            }
            Some('F') | Some('U') => out.push_str(&list.join(" ")),
            // %i is standalone-only; inside a word it produces nothing
            Some('i') => {}
            Some('c') => out.push_str(&ctx.name),
            Some('k') => {
                if let Some(d) = &ctx.desktop_file {
                    out.push_str(d);
                }
            }
            // deprecated or unknown: removed
            _ => {}
        }
    }
    out
}

/// Tokenise an `Exec` value per the freedesktop quoting rules.
fn tokenize_exec(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_double = false;
    let mut in_single = false;
    let mut has_content = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if in_single {
            if c == '\'' {
                in_single = false;
            } else {
                cur.push(c);
            }
            continue;
        }
        if in_double {
            match c {
                '"' => in_double = false,
                '\\' => match chars.next() {
                    // inside double quotes, backslash escapes only " ` $ \ newline
                    Some(n @ ('"' | '`' | '$' | '\\')) => cur.push(n),
                    Some('\n') => {}
                    Some(n) => {
                        cur.push('\\');
                        cur.push(n);
                    }
                    None => cur.push('\\'),
                },
                _ => cur.push(c),
            }
            continue;
        }
        match c {
            '\'' => {
                in_single = true;
                has_content = true;
            }
            '"' => {
                in_double = true;
                has_content = true;
            }
            '\\' => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
                has_content = true;
            }
            c if c.is_whitespace() => {
                if has_content || !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                    has_content = false;
                }
            }
            _ => {
                cur.push(c);
                has_content = true;
            }
        }
    }
    if has_content || !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

// ------------------------------------------------------------- registry

/// One installed application from the registry scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    /// Desktop-file id, e.g. `org.gnome.TextEditor.desktop`.
    pub id: String,
    /// Path of the `.desktop` file.
    pub path: PathBuf,
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub icon: Option<String>,
    /// Raw `Exec` template.
    pub exec: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    pub dbus_activatable: bool,
    pub terminal: bool,
    pub startup_wm_class: Option<String>,
    pub splash_color: Option<String>,
    /// Freedesktop "desktop-only" heuristic for convergence §3: apps that
    /// request a large form factor. Kept here; shell greys rather than hides.
    pub desktop_only: bool,
    pub x_glaze: BTreeMap<String, String>,
}

impl AppEntry {
    /// Build a launchable command; `ctx.files` filled by caller.
    pub fn command(&self, ctx: &ExecContext) -> Option<Vec<String>> {
        if self.exec.trim().is_empty() {
            return None;
        }
        let mut ctx = ctx.clone();
        if ctx.name.is_empty() {
            ctx.name = self.name.clone();
        }
        if ctx.icon.is_none() {
            ctx.icon = self.icon.clone();
        }
        if ctx.desktop_file.is_none() {
            ctx.desktop_file = Some(self.path.to_string_lossy().to_string());
        }
        let argv = exec_argv(&self.exec, &ctx);
        if argv.is_empty() { None } else { Some(argv) }
    }

    /// Shelf categories.
    pub fn shelf_categories(&self) -> Vec<crate::shelf::Category> {
        crate::shelf::categorize(&self.categories)
    }

    /// `X-Glaze-SplashColor`, else icon-plate fallback handled by caller.
    pub fn splash_color(&self) -> Option<&str> {
        self.splash_color.as_deref()
    }
}

/// `XDG_DATA_HOME` + `XDG_DATA_DIRS`, returning `applications/` subdirs.
/// `data_home` defaults to `~/.local/share`, `data_dirs` to
/// `/usr/local/share:/usr/share`. Pure: pass env values in.
pub fn applications_dirs(
    data_home: Option<&str>,
    data_dirs: Option<&str>,
    home: &str,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let home_dir = data_home
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(home).join(".local/share"));
    out.push(home_dir.join("applications"));
    let dirs = data_dirs
        .filter(|s| !s.is_empty())
        .unwrap_or("/usr/local/share:/usr/share");
    for d in dirs.split(':').filter(|s| !s.is_empty()) {
        out.push(Path::new(d).join("applications"));
    }
    out
}

/// Compute the freedesktop desktop-file id for `file` inside `applications_dir`:
/// relative path with `/` replaced by `-`.
pub fn desktop_file_id(applications_dir: &Path, file: &Path) -> Option<String> {
    let rel = file.strip_prefix(applications_dir).ok()?;
    Some(rel.to_string_lossy().replace('/', "-"))
}

/// Scan `dirs` (in precedence order; earlier wins) for `*.desktop` files,
/// recursively, returning visible applications sorted by name
/// (case-insensitive). `current_desktops` e.g. `["Glaze"]`. `Hidden`
/// entries mask lower-priority duplicates; `NoDisplay`, non-applications,
/// `OnlyShowIn`/`NotShowIn` are filtered. `TryExec` is *not* checked here
/// (caller has PATH; see [`DesktopEntry::try_exec_ok`]).
pub fn scan(dirs: &[PathBuf], current_desktops: &[String]) -> Vec<AppEntry> {
    let mut seen: BTreeMap<String, AppEntry> = BTreeMap::new();
    // ids already considered at a higher priority (masks lower copies)
    let mut considered: Vec<String> = Vec::new();
    for dir in dirs {
        let mut files = Vec::new();
        collect_desktop_files(dir, &mut files);
        // deterministic order within a directory
        files.sort();
        for file in files {
            let Some(id) = desktop_file_id(dir, &file) else {
                continue;
            };
            if considered.iter().any(|m| m == &id) {
                continue; // higher-priority copy already considered
            }
            let Ok(contents) = std::fs::read_to_string(&file) else {
                continue;
            };
            let Ok(entry) = parse(&contents) else {
                continue;
            };
            considered.push(id.clone());
            if entry.hidden {
                continue; // explicitly deleted; masks lower copies
            }
            if !entry.should_show(current_desktops) {
                continue;
            }
            seen.insert(id.clone(), to_app_entry(id, file.clone(), entry));
        }
    }
    let mut out: Vec<AppEntry> = seen.into_values().collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

fn to_app_entry(id: String, path: PathBuf, e: DesktopEntry) -> AppEntry {
    AppEntry {
        id,
        path,
        name: e.name.clone(),
        generic_name: e.generic_name.clone(),
        comment: e.comment.clone(),
        icon: e.icon.clone(),
        exec: e.exec.clone(),
        categories: e.categories.clone(),
        keywords: e.keywords.clone(),
        only_show_in: e.only_show_in.clone(),
        not_show_in: e.not_show_in.clone(),
        dbus_activatable: e.dbus_activatable,
        terminal: e.terminal,
        startup_wm_class: e.startup_wm_class.clone(),
        splash_color: e.splash_color.clone(),
        desktop_only: desktop_only(&e),
        x_glaze: e.x_glaze.clone(),
    }
}

fn desktop_only(e: &DesktopEntry) -> bool {
    // convergence §3 form-factor hints, conservative reading
    let keys = ["X-Glaze-FormFactor", "X-Purism-FormFactor"];
    for k in keys {
        if let Some(v) = e
            .extra
            .get(k)
            .or_else(|| e.x_glaze.get(k.trim_start_matches("X-Glaze-")))
        {
            let v = v.to_lowercase();
            if v.contains("desktop") && !v.contains("mobile") && !v.contains("phone") {
                return true;
            }
        }
    }
    false
}

fn collect_desktop_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_desktop_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "desktop") {
            out.push(path);
        }
    }
}

/// Simple app search for the Search surface (design §2.4 subset): case-folded
/// substring over name, generic name, keywords, comment. Returns indices
/// sorted: prefix matches first, then substring.
pub fn search<'a>(apps: &'a [AppEntry], query: &str) -> Vec<&'a AppEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return apps.iter().collect();
    }
    let mut scored: Vec<(u8, &AppEntry)> = Vec::new();
    for a in apps {
        let name = a.name.to_lowercase();
        let generic = a.generic_name.to_lowercase();
        let hit_name = name.contains(&q);
        let hit_generic = generic.contains(&q);
        let hit_kw = a.keywords.iter().any(|k| k.to_lowercase().contains(&q));
        let hit_comment = a.comment.to_lowercase().contains(&q);
        if !(hit_name || hit_generic || hit_kw || hit_comment) {
            continue;
        }
        let score = if name.starts_with(&q) {
            0
        } else if hit_name {
            1
        } else if hit_kw || hit_generic {
            2
        } else {
            3
        };
        scored.push((score, a));
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().map(|(_, a)| a).collect()
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# comment
[Desktop Entry]
Type=Application
Name=Text Editor
Name[es]=Editor de texto
Name[pt_BR]=Editor de texto
GenericName=Editor
Comment=Edit text files
Exec=gedit %U
TryExec=gedit
Icon=org.gnome.gedit
Categories=Utility;TextEditor;GTK;
Keywords=text;editor;
MimeType=text/plain;
NoDisplay=false
DBusActivatable=true
X-Glaze-SplashColor=#2B2926
X-Glaze-EdgeBack=key

[Desktop Action new-window]
Name=New Window
Exec=gedit --new-window
";

    #[test]
    fn parses_group_and_ignores_others() {
        let e = parse(SAMPLE).unwrap();
        assert_eq!(e.entry_type, EntryType::Application);
        assert_eq!(e.name, "Text Editor");
        assert_eq!(e.name_for_locale("es"), "Editor de texto");
        assert_eq!(e.name_for_locale("es_ES"), "Editor de texto");
        assert_eq!(e.name_for_locale("pt-BR"), "Editor de texto");
        assert_eq!(e.name_for_locale("de"), "Text Editor");
        assert_eq!(e.exec, "gedit %U");
        assert_eq!(e.try_exec.as_deref(), Some("gedit"));
        assert_eq!(e.icon.as_deref(), Some("org.gnome.gedit"));
        assert_eq!(e.categories, vec!["Utility", "TextEditor", "GTK"]);
        assert_eq!(e.keywords, vec!["text", "editor"]);
        assert!(e.dbus_activatable);
        assert!(!e.no_display);
        assert_eq!(e.splash_color.as_deref(), Some("#2B2926"));
        assert_eq!(e.x_glaze.get("EdgeBack").map(String::as_str), Some("key"));
        // [Desktop Action] group ignored
        assert!(!e.extra.contains_key("Exec=gedit --new-window"));
    }

    #[test]
    fn missing_group_or_name_rejected() {
        assert_eq!(parse("Name=x").unwrap_err(), DesktopError::MissingGroup);
        assert_eq!(
            parse("[Desktop Entry]\nType=Application\nExec=x").unwrap_err(),
            DesktopError::MissingName
        );
    }

    #[test]
    fn string_escapes_and_list_escapes() {
        let e = parse("[Desktop Entry]\nName=A\\sB\nCategories=One\\;Two;Three;;\n").unwrap();
        assert_eq!(e.name, "A B");
        assert_eq!(e.categories, vec!["One;Two", "Three"]);
    }

    #[test]
    fn visibility_rules() {
        let e = parse(SAMPLE).unwrap();
        let none: Vec<String> = vec![];
        assert!(e.should_show(&none));
        let glaze = vec!["Glaze".to_string()];
        assert!(e.should_show(&glaze));
        // OnlyShowIn
        let only = parse("[Desktop Entry]\nName=x\nExec=x\nOnlyShowIn=KDE;").unwrap();
        assert!(!only.should_show(&glaze));
        assert!(only.should_show(&["kde".to_string()]));
        // NotShowIn
        let not = parse("[Desktop Entry]\nName=x\nExec=x\nNotShowIn=Glaze;").unwrap();
        assert!(not.should_show(&none));
        assert!(!not.should_show(&glaze));
        // NoDisplay / Hidden / non-app / no exec
        for t in [
            "[Desktop Entry]\nName=x\nExec=x\nNoDisplay=true",
            "[Desktop Entry]\nName=x\nExec=x\nHidden=true",
            "[Desktop Entry]\nName=x\nType=Link\nURL=https://x",
            "[Desktop Entry]\nName=x",
        ] {
            assert!(!parse(t).unwrap().should_show(&none), "{t}");
        }
        // DBusActivatable without Exec shows
        let dbus = parse("[Desktop Entry]\nName=x\nDBusActivatable=true").unwrap();
        assert!(dbus.should_show(&none));
    }

    #[test]
    fn exec_field_codes() {
        let ctx = ExecContext {
            file: Some("/tmp/a b.txt".into()),
            files: vec!["/tmp/a".into(), "/tmp/b".into()],
            icon: Some("gedit".into()),
            name: "Text Editor".into(),
            desktop_file: Some("/usr/share/applications/gedit.desktop".into()),
        };
        // %U list replacement, quoted args, %%
        assert_eq!(
            exec_argv("gedit %U", &ctx),
            vec!["gedit", "/tmp/a", "/tmp/b"]
        );
        assert_eq!(
            exec_argv("gedit \"%f\"", &ctx),
            vec!["gedit", "/tmp/a b.txt"]
        );
        assert_eq!(exec_argv("x 100%%", &ctx), vec!["x", "100%"]);
        assert_eq!(
            exec_argv("x %f %F %u", &ctx),
            vec!["x", "/tmp/a b.txt", "/tmp/a", "/tmp/b", "/tmp/a b.txt"]
        );
        // no files: %f/%F/%u/%U produce nothing
        let empty = ExecContext::empty("x");
        assert_eq!(exec_argv("x %f", &empty), vec!["x"]);
        assert_eq!(exec_argv("x %F", &empty), vec!["x"]);
        // %c / %k
        assert_eq!(exec_argv("x %c", &ctx), vec!["x", "Text Editor"]);
        assert_eq!(
            exec_argv("x %k", &ctx),
            vec!["x", "/usr/share/applications/gedit.desktop"]
        );
        // deprecated + unknown removed
        assert_eq!(exec_argv("x %d %n %v %m %z", &empty), vec!["x"]);
        // quoting and escapes
        assert_eq!(exec_argv("a 'b c' d", &empty), vec!["a", "b c", "d"]);
        assert_eq!(exec_argv("a\\ b", &empty), vec!["a b"]);
        assert_eq!(exec_argv("a=\"x y\"", &empty), vec!["a=x y"]);
    }

    #[test]
    fn shelf_categories_from_entry() {
        let e = parse(SAMPLE).unwrap();
        assert!(
            e.shelf_categories()
                .contains(&crate::shelf::Category::Utilities)
        );
    }

    // ------------------------------------------------------------ scan

    fn write(dir: &Path, rel: &str, contents: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, contents).unwrap();
    }

    #[test]
    fn scan_precedence_visibility_and_sorting() {
        let root = crate::store::temp_dir("desktop-scan");
        let user = root.join("user");
        let sys = root.join("sys");
        // same id in user + system: user wins
        write(
            &user,
            "app.desktop",
            "[Desktop Entry]\nName=User App\nExec=a\n",
        );
        write(
            &sys,
            "app.desktop",
            "[Desktop Entry]\nName=System App\nExec=a\n",
        );
        write(
            &sys,
            "zzz.desktop",
            "[Desktop Entry]\nName=Another\nExec=z\n",
        );
        // hidden user copy masks system copy
        write(
            &user,
            "gone.desktop",
            "[Desktop Entry]\nName=Gone\nHidden=true\n",
        );
        write(&sys, "gone.desktop", "[Desktop Entry]\nName=Gone\nExec=g\n");
        // NoDisplay filtered; Link filtered; subdir ids
        write(
            &sys,
            "hidden.desktop",
            "[Desktop Entry]\nName=H\nExec=h\nNoDisplay=true\n",
        );
        write(
            &sys,
            "link.desktop",
            "[Desktop Entry]\nName=L\nType=Link\nURL=x\n",
        );
        write(
            &sys,
            "sub/nested.desktop",
            "[Desktop Entry]\nName=Nested\nExec=n\n",
        );
        let apps = scan(&[user.clone(), sys.clone()], &[]);
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["Another", "Nested", "User App"]);
        // nested id uses '-'
        assert_eq!(
            apps.iter().find(|a| a.name == "Nested").unwrap().id,
            "sub-nested.desktop"
        );
        // empty / missing dirs fine
        assert!(scan(&[root.join("nope")], &[]).is_empty());
    }

    #[test]
    fn applications_dirs_xdg() {
        let dirs = applications_dirs(None, None, "/home/u");
        assert_eq!(dirs[0], PathBuf::from("/home/u/.local/share/applications"));
        assert!(dirs.contains(&PathBuf::from("/usr/share/applications")));
        assert!(dirs.contains(&PathBuf::from("/usr/local/share/applications")));
        let custom = applications_dirs(Some("/data"), Some("/a:/b"), "/home/u");
        assert_eq!(custom[0], PathBuf::from("/data/applications"));
        assert_eq!(custom[1], PathBuf::from("/a/applications"));
        assert_eq!(custom[2], PathBuf::from("/b/applications"));
    }

    #[test]
    fn desktop_file_id_computation() {
        let base = Path::new("/usr/share/applications");
        assert_eq!(
            desktop_file_id(base, Path::new("/usr/share/applications/a/b.desktop")).as_deref(),
            Some("a-b.desktop")
        );
        assert!(desktop_file_id(base, Path::new("/elsewhere/a.desktop")).is_none());
    }

    #[test]
    fn app_search_ranking() {
        let mk = |name: &str, kw: &[&str]| AppEntry {
            id: name.into(),
            path: PathBuf::new(),
            name: name.into(),
            generic_name: String::new(),
            comment: String::new(),
            icon: None,
            exec: "x".into(),
            categories: vec![],
            keywords: kw.iter().map(|s| s.to_string()).collect(),
            only_show_in: vec![],
            not_show_in: vec![],
            dbus_activatable: false,
            terminal: false,
            startup_wm_class: None,
            splash_color: None,
            desktop_only: false,
            x_glaze: BTreeMap::new(),
        };
        let apps = vec![
            mk("Files", &[]),
            mk("File Manager", &[]),
            mk("Notes", &["file"]),
        ];
        let r = search(&apps, "file");
        assert_eq!(r[0].name, "File Manager"); // prefix match first... 
        // (sorted by score then name; "File Manager" name-starts-with; "Files" prefix too)
        assert!(r.iter().any(|a| a.name == "Notes"));
        assert!(search(&apps, "zzz").is_empty());
        assert_eq!(search(&apps, "").len(), 3);
    }
}
