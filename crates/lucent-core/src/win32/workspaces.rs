//! Multi-window Workspace Layout presets: snapshot and restore visible app window positions
//! across monitors using safe Win32 window enumeration (no `OpenProcess` memory reading).

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    IsZoomed, SW_MAXIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow,
};
use windows::core::BOOL;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedWindow {
    pub exe: String,
    pub title: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayout {
    pub name: String,
    pub windows: Vec<SavedWindow>,
}

/// Clamps a saved window rect into safe positive bounds so a missing monitor never hides it off-screen. Pure.
pub fn clamp_window_rect(w: &SavedWindow) -> (i32, i32, i32, i32) {
    let width = w.width.clamp(200, 10_000);
    let height = w.height.clamp(120, 10_000);
    let left = w.left.clamp(-8_000, 16_000);
    let top = w.top.clamp(-4_000, 8_000);
    (left, top, width, height)
}

/// Lists visible titled top-level windows with their executable names and screen bounds.
pub fn snapshot(name: &str) -> WorkspaceLayout {
    let mut windows = Vec::new();
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = unsafe { &mut *(lparam.0 as *mut Vec<SavedWindow>) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let got = GetWindowTextW(hwnd, &mut buf);
            if got <= 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&buf[..got as usize]);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Some(path) = super::apps_enum::process_image_path(pid) else { return BOOL(1) };
            let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
            if exe.is_empty() || exe == "lucent-obsidian.exe" || exe == "explorer.exe" {
                return BOOL(1);
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_err() {
                return BOOL(1);
            }
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            if width < 160 || height < 100 {
                return BOOL(1);
            }
            out.push(SavedWindow {
                exe,
                title,
                left: rect.left,
                top: rect.top,
                width,
                height,
                maximized: IsZoomed(hwnd).as_bool(),
            });
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut windows as *mut Vec<SavedWindow> as isize));
    }
    WorkspaceLayout { name: name.trim().to_string(), windows }
}

/// Restores matching running windows to the positions saved in `layout`. Returns how many windows were moved.
pub fn restore(layout: &WorkspaceLayout) -> usize {
    struct Ctx<'a> {
        items: &'a [SavedWindow],
        used: Vec<bool>,
        moved: usize,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx<'_>) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Some(path) = super::apps_enum::process_image_path(pid) else { return BOOL(1) };
            let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
            if let Some(i) = ctx.items.iter().enumerate().position(|(idx, s)| !ctx.used[idx] && s.exe == exe) {
                ctx.used[i] = true;
                let s = &ctx.items[i];
                let (x, y, w, h) = clamp_window_rect(s);
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                if s.maximized {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
                ctx.moved += 1;
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx { items: &layout.windows, used: vec![false; layout.windows.len()], moved: 0 };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx<'_> as isize));
    }
    ctx.moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_rects_clamp_and_round_trip() {
        let w = SavedWindow { exe: "code.exe".into(), title: "VS Code".into(), left: -50_000, top: 20, width: 50, height: 900, maximized: false };
        assert_eq!(clamp_window_rect(&w), (-8_000, 20, 200, 900));
        let layout = WorkspaceLayout { name: "Dev".into(), windows: vec![w] };
        let json = serde_json::to_string(&layout).unwrap();
        let back: WorkspaceLayout = serde_json::from_str(&json).unwrap();
        assert_eq!(back, layout);
    }
}
