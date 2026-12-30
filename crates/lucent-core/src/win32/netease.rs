//! NetEase Cloud Music (`cloudmusic.exe`) desktop player integration (#260).
//!
//! NetEase Cloud Music does not always publish SMTC sessions or leaves SMTC metadata blank; its
//! main `OrpheusBrowserHost` window title reliably displays `Track - Artist`. This module provides
//! AUMID matching, window-title parsing, window lookup, and focus/launch fallback alongside `liner`.

use std::collections::HashMap;
use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowRect, IsIconic, IsWindowVisible,
    SW_RESTORE, ShowWindow,
};
use windows::core::BOOL;

use super::{apps_enum, from_wide};

pub const APP_NAME: &str = "NetEase Cloud Music";
const EXE_NAME: &str = "cloudmusic.exe";
const HOST_CLASS: &str = "OrpheusBrowserHost";

/// Non-track window titles shown when NetEase Cloud Music is idle or on a menu screen.
const IDLE_TITLES: &[&str] = &[
    "网易云音乐",
    "netease cloud music",
    "cloudmusic",
    "迷你播放器",
    "桌面歌词",
    "default ime",
    "msctfime ui",
];

/// True when an SMTC `SourceAppUserModelId` belongs to NetEase Cloud Music.
pub fn is_netease_aumid(aumid: &str) -> bool {
    let lower = aumid.to_ascii_lowercase();
    lower.contains("cloudmusic") || lower.contains("netease") || lower.contains("orpheus")
}

/// Parse NetEase Cloud Music's window title (`Track - Artist` or `Track - Artist - 网易云音乐`).
/// Returns `None` when the window carries no active track.
pub fn parse_window_title(title: &str) -> Option<(String, String)> {
    let mut text = title.trim();
    if text.is_empty() {
        return None;
    }
    for suffix in [" - 网易云音乐", " - NetEase Cloud Music", " — 网易云音乐", " – 网易云音乐"] {
        if let Some(head) = text.strip_suffix(suffix) {
            text = head.trim();
            break;
        }
    }
    let text = text.trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—' | '·' | '|'));
    let lower = text.to_ascii_lowercase();
    if text.is_empty() || IDLE_TITLES.iter().any(|idle| lower == *idle) {
        return None;
    }
    for sep in [" - ", " — ", " – ", " · "] {
        if let Some((track, artist)) = text.rsplit_once(sep) {
            let (track, artist) = (track.trim(), artist.trim());
            if !track.is_empty() && !artist.is_empty() {
                return Some((track.to_string(), artist.to_string()));
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct NeteaseWindow {
    pub hwnd: isize,
    pub class: String,
    pub title: String,
    pub visible: bool,
    pub area: i64,
}

struct EnumState {
    pids: HashMap<u32, bool>,
    found: Vec<NeteaseWindow>,
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    if len == 0 { String::new() } else { from_wide(&buf[..len]) }
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = unsafe { &mut *(lparam.0 as *mut EnumState) };
    let pid = apps_enum::window_pid(hwnd);
    if pid == 0 {
        return BOOL(1);
    }
    let is_netease = *state.pids.entry(pid).or_insert_with(|| {
        apps_enum::process_image_path(pid).is_some_and(|path| {
            Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(EXE_NAME))
        })
    });
    if !is_netease {
        return BOOL(1);
    }
    unsafe {
        if GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()) {
            return BOOL(1);
        }
        let mut rect = RECT::default();
        let _ = GetWindowRect(hwnd, &mut rect);
        state.found.push(NeteaseWindow {
            hwnd: hwnd.0 as isize,
            class: class_name(hwnd),
            title: apps_enum::window_title(hwnd),
            visible: IsWindowVisible(hwnd).as_bool(),
            area: i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top),
        });
    }
    BOOL(1)
}

pub fn windows() -> Vec<NeteaseWindow> {
    let mut state = EnumState { pids: HashMap::new(), found: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut state as *mut EnumState as isize));
    }
    state.found
}

/// Prefer `OrpheusBrowserHost`, then largest visible titled window.
pub fn main_window(windows: &[NeteaseWindow]) -> Option<&NeteaseWindow> {
    windows
        .iter()
        .find(|w| w.class == HOST_CLASS && !w.title.trim().is_empty())
        .or_else(|| windows.iter().filter(|w| w.visible && !w.title.trim().is_empty()).max_by_key(|w| w.area))
}

/// `(track, artist)` from the running NetEase Cloud Music window title, if playing.
pub fn window_metadata() -> Option<(String, String)> {
    let all = windows();
    main_window(&all)
        .and_then(|w| parse_window_title(&w.title))
        .or_else(|| all.iter().filter_map(|w| parse_window_title(&w.title)).next())
}

/// Bring the running NetEase Cloud Music window to the foreground.
pub fn focus() -> bool {
    let all = windows();
    let Some(w) = main_window(&all) else { return false };
    let hwnd = HWND(w.hwnd as *mut core::ffi::c_void);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
    apps_enum::focus(hwnd);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_netease_window_titles() {
        assert_eq!(parse_window_title("晴天 - 周杰伦"), Some(("晴天".into(), "周杰伦".into())));
        assert_eq!(parse_window_title("Song - Remastered - Artist"), Some(("Song - Remastered".into(), "Artist".into())));
        assert_eq!(parse_window_title("夜曲 - 周杰伦 - 网易云音乐"), Some(("夜曲".into(), "周杰伦".into())));
        assert_eq!(parse_window_title("网易云音乐"), None);
        assert_eq!(parse_window_title("NetEase Cloud Music"), None);
        assert_eq!(parse_window_title("   "), None);
        assert_eq!(parse_window_title("NoArtistTitle"), None);
    }

    #[test]
    fn matches_netease_aumids() {
        assert!(is_netease_aumid("cloudmusic.exe"));
        assert!(is_netease_aumid("NetEase.CloudMusic_1234"));
        assert!(is_netease_aumid("OrpheusBrowserHost"));
        assert!(!is_netease_aumid("Spotify.exe"));
        assert!(!is_netease_aumid("Liner.exe"));
    }

    #[test]
    fn main_window_prefers_orpheus_browser_host() {
        let wins = vec![
            NeteaseWindow { hwnd: 1, class: "Chrome_WidgetWin_1".into(), title: "Other".into(), visible: true, area: 1_000_000 },
            NeteaseWindow { hwnd: 2, class: HOST_CLASS.into(), title: "晴天 - 周杰伦".into(), visible: false, area: 0 },
        ];
        assert_eq!(main_window(&wins).map(|w| w.hwnd), Some(2));
    }
}
