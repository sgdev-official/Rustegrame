//! Cross-platform application paths.
//!
//! Rustegrams deliberately avoids large "xdg" / "directories" dependencies.
//! The handful of paths we need are resolved directly from the environment.

use std::path::PathBuf;

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_dir() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("AppData").join("Roaming"))
            .join("Rustegrams")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"))
            .join("rustegrams")
    }
}

pub fn data_dir() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("AppData").join("Local"))
            .join("Rustegrams")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local").join("share"))
            .join("rustegrams")
    }
}

pub fn cache_dir() -> PathBuf {
    data_dir().join("cache")
}

pub fn downloads_dir() -> PathBuf {
    data_dir().join("downloads")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.toml")
}

pub fn theme_path() -> PathBuf {
    config_dir().join("theme.toml")
}

pub fn theme_json_path() -> PathBuf {
    config_dir().join("theme.json")
}

pub fn session_path() -> PathBuf {
    data_dir().join("session.sqlite")
}

/// Create every directory the client may write to.
pub fn ensure_dirs() {
    for dir in [config_dir(), data_dir(), cache_dir(), downloads_dir()] {
        let _ = std::fs::create_dir_all(dir);
    }
}
