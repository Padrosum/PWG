//! Ayar, veri ve önbellek klasörleri.
//!
//! Linux ve diğer Unix'ler: XDG (`$XDG_CONFIG_HOME/pwg`, `$XDG_DATA_HOME/pwg`,
//! `$XDG_CACHE_HOME/pwg`; yoksa `~/.config`, `~/.local/share`, `~/.cache`).
//! Windows: ayarlar `%APPDATA%\PWG` (gezici profil), kayıt, tekrar ve
//! haritalar `%LOCALAPPDATA%\PWG`, önbellek `%LOCALAPPDATA%\PWG\cache`.
//! Büyük harita paketleri gezici profile girmesin diye veri yereldedir.

use std::path::PathBuf;

#[cfg(not(windows))]
fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback)))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(windows)]
fn known(var: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("PWG")
}

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    return known("APPDATA");
    #[cfg(not(windows))]
    xdg("XDG_CONFIG_HOME", ".config").join("pwg")
}

pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    return known("LOCALAPPDATA");
    #[cfg(not(windows))]
    xdg("XDG_DATA_HOME", ".local/share").join("pwg")
}

pub fn cache_dir() -> PathBuf {
    #[cfg(windows)]
    return known("LOCALAPPDATA").join("cache");
    #[cfg(not(windows))]
    xdg("XDG_CACHE_HOME", ".cache").join("pwg")
}

/// Windows'ta alt süreç (curl, tarayıcı açıcı) konsol penceresi açmasın.
pub fn quiet(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
