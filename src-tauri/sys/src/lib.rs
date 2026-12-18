//! Системная часть Saar: всё, что зависит от Windows, собрано здесь,
//! чтобы приложение (src-tauri/src) оставалось простым.
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Audio {
    pub volume: u8,
    pub muted: bool,
    pub device: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Power {
    pub has_battery: bool,
    pub plugged: bool,
    pub percent: u8,
}

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
mod stub {
    use super::*;
    pub fn init_thread() {}
    pub fn media() -> Option<Media> { None }
    pub fn media_art() -> Option<Vec<u8>> { None }
    pub fn media_control(_action: &str) {}
    pub fn audio() -> Option<Audio> { None }
    pub fn power() -> Option<Power> { None }
    pub fn fullscreen() -> bool { false }
    pub fn foreground_debug() -> String { String::new() }
    pub fn cursor() -> Option<(i32, i32)> { None }
    pub fn focus_app(_aumid: &str) {}
}
#[cfg(not(windows))]
pub use stub::*;
