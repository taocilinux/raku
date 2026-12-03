//! Small persistence helpers: atomic writes and corruption-tolerant loads.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Directory holding Raku app data (`$XDG_DATA_HOME/raku`).
pub fn data_dir() -> PathBuf {
    data_home().join("raku")
}

/// Directory for Raku settings (`$XDG_CONFIG_HOME/glaze`).
pub fn config_dir() -> PathBuf {
    config_home().join("glaze")
}

/// Home directory (`$HOME`, then `$USERPROFILE` on non-Unix hosts).
pub fn home_dir() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("HOME")
        && !h.is_empty()
    {
        return Some(PathBuf::from(h));
    }
    if let Some(h) = std::env::var_os("USERPROFILE")
        && !h.is_empty()
    {
        return Some(PathBuf::from(h));
    }
    None
}

fn xdg_dir(var: &str, fallback: &str) -> PathBuf {
    if let Some(v) = std::env::var_os(var)
        && !v.is_empty()
    {
        return PathBuf::from(v);
    }
    home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(fallback)
}

/// `$XDG_DATA_HOME` (default `~/.local/share`).
pub fn data_home() -> PathBuf {
    xdg_dir("XDG_DATA_HOME", ".local/share")
}

/// `$XDG_CONFIG_HOME` (default `~/.config`).
pub fn config_home() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config")
}

/// Write `bytes` to `path` via a temp file + rename so a crash never leaves a
/// half-written file. Creates parent directories.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Serialise `value` as pretty JSON and write it atomically.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    write_atomic(path, &text)
}

/// Load JSON from `path`. Missing file gives `None`. A corrupt file is moved
/// aside to `<name>.bak` (never silently overwritten) and `None` is returned.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(_) => {
            let _ = std::fs::rename(path, path.with_extension("bak"));
            None
        }
    }
}

#[cfg(test)]
pub(crate) fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "raku-core-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_corruption() {
        let dir = temp_dir("store");
        let p = dir.join("a.json");
        save_json(&p, &vec![1, 2, 3]).unwrap();
        assert_eq!(load_json::<Vec<i32>>(&p), Some(vec![1, 2, 3]));
        std::fs::write(&p, "not json").unwrap();
        assert_eq!(load_json::<Vec<i32>>(&p), None);
        assert!(dir.join("a.bak").exists());
        assert!(!p.exists());
    }
}
