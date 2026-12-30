//! Lucent's Alt+Tab: a glass card in the middle of the main screen, one cell per open window (icon, title,
//! live DWM preview), most recently used first. `win_key` takes the keys and calls in here; nothing is ever activated
//! before the switch itself, so the window in front keeps the keyboard and Escape leaves everything as it was.

use lucent_core::win32::sfx::{self, Sfx};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lucent_core::i18n::Lang;
use lucent_core::win32::win_key::{self, AltKey};
use lucent_core::win32::{admin_keys, apps_enum, genie, window_previews};
use lucent_render::{Gpu, Quad};
use parking_lot::Mutex;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromWindow};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOTOWNER, GetAncestor, GetForegroundWindow, GetLastActivePopup, GetWindowRect, IsIconic, IsZoomed};
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;

use crate::overlay;
use crate::panel::{Panel, Style};
use crate::ui::paint::Align;
use crate::widgets::data::Data;
use crate::widgets::ui::inside;

const RADIUS: f32 = 24.0;
/// Card padding; a cell's radius is `RADIUS - EDGE` (concentric).
const EDGE: f32 = 12.0;
const GAP: f32 = 4.0;
const PAD: f32 = 10.0;
/// Icon and title above the preview.
const HEAD: f32 = 28.0;
/// Preview box at full size.
const THUMB: (f32, f32) = (248.0, 148.0);
/// A quick Alt+Tab switches without showing anything.
const DELAY: Duration = Duration::from_millis(70);
/// How far (px) the pointer goes before it takes the selection from the keys.
const HOVER_PX: i32 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: i64,
    title: String,
    icon: String,
    minimized: bool,
    active: bool,
    /// Windows 11 Snap Group member HWNDs (len >= 2 for a synthetic Snap Group entry, empty for a single window, #321).
    pub group: Vec<i64>,
    pub group_icons: Vec<String>,
}

/// Geometry metadata used to detect Windows 11 Snap Groups cleanly without COM/private shell APIs.
#[derive(Clone, Copy, Debug)]
struct SnapCandidate {
    index: usize,
    monitor: isize,
    rect: RECT,
}

fn rect_area(r: RECT) -> i64 {
    i64::from((r.right - r.left).max(0)) * i64::from((r.bottom - r.top).max(0))
}

fn overlap_area(a: RECT, b: RECT) -> i64 {
    let x = (a.right.min(b.right) - a.left.max(b.left)).max(0);
    let y = (a.bottom.min(b.bottom) - a.top.max(b.top)).max(0);
    i64::from(x) * i64::from(y)
}

/// True when `a` and `b` share an adjacent horizontal or vertical snapped edge (allowing DWM invisible border ~12 px).
fn edges_touch(a: RECT, b: RECT) -> bool {
    const TOL: i32 = 24;
    let h_touch = ((a.right - b.left).abs() <= TOL || (b.right - a.left).abs() <= TOL)
        && (a.bottom.min(b.bottom) - a.top.max(b.top)) > 48;
    let v_touch = ((a.bottom - b.top).abs() <= TOL || (b.bottom - a.top).abs() <= TOL)
        && (a.right.min(b.right) - a.left.max(b.left)) > 48;
    h_touch || v_touch
}

/// Detect Windows 11 Snap Groups (2..=4 non-overlapping tiled windows covering >= 78% of their monitor's work area).
fn detect_snap_groups(candidates: &[SnapCandidate], work_for: impl Fn(isize) -> Option<RECT>) -> Vec<Vec<usize>> {
    let mut groups = Vec::new();
    let mut used = vec![false; candidates.len()];
    for i in 0..candidates.len() {
        if used[i] {
            continue;
        }
        let mon = candidates[i].monitor;
        let Some(work) = work_for(mon) else { continue };
        let work_area = rect_area(work);
        if work_area <= 0 {
            continue;
        }
        let a_area = rect_area(candidates[i].rect);
        // Skip tiny popups and full-screen/maximized single windows (>= 92% of work area).
        if a_area * 100 < work_area * 15 || a_area * 100 >= work_area * 92 {
            continue;
        }
        let mut cluster = vec![i];
        let mut sum_area = a_area;
        for j in (i + 1)..candidates.len() {
            if used[j] || candidates[j].monitor != mon || cluster.len() >= 4 {
                continue;
            }
            let rj = candidates[j].rect;
            let aj = rect_area(rj);
            if aj * 100 < work_area * 15 || aj * 100 >= work_area * 92 {
                continue;
            }
            let non_overlapping = cluster.iter().all(|&k| {
                let rk = candidates[k].rect;
                let smaller = rect_area(rk).min(aj).max(1);
                overlap_area(rk, rj) * 100 < smaller * 10
            });
            let touches = cluster.iter().any(|&k| edges_touch(candidates[k].rect, rj));
            if non_overlapping && touches {
                cluster.push(j);
                sum_area += aj;
            }
        }
        if cluster.len() >= 2 && sum_area * 100 >= work_area * 78 {
            for &c in &cluster {
                used[c] = true;
            }
            groups.push(cluster.into_iter().map(|c| candidates[c].index).collect());
        }
    }
    groups
}

/// Insert synthetic Snap Group entries right after their first member window so Alt+Tab offers both individual
/// windows and the combined Windows 11 Snap Group (#321).
fn with_snap_groups(mut wins: Vec<Win>, groups: Vec<Vec<usize>>) -> Vec<Win> {
    let mut insertions: Vec<(usize, Win)> = Vec::new();
    for members in groups {
        if members.len() < 2 {
            continue;
        }
        let anchor = members[0];
        let hwnds: Vec<i64> = members.iter().filter_map(|&idx| wins.get(idx).map(|w| w.hwnd)).collect();
        let icons: Vec<String> = members.iter().filter_map(|&idx| wins.get(idx).map(|w| w.icon.clone())).collect();
        let title = members
            .iter()
            .filter_map(|&idx| wins.get(idx).map(|w| w.title.as_str()))
            .filter(|t| !t.is_empty())
            .take(3)
            .collect::<Vec<_>>()
            .join(" + ");
        let active = members.iter().any(|&idx| wins.get(idx).is_some_and(|w| w.active));
        if hwnds.len() >= 2 {
            insertions.push((
                anchor + 1,
                Win {
                    hwnd: hwnds[0],
                    title: if title.is_empty() { "Snap Group".into() } else { title },
                    icon: icons.first().cloned().unwrap_or_default(),
                    minimized: false,
                    active,
                    group: hwnds,
                    group_icons: icons,
                },
            ));
        }
    }
    insertions.sort_by(|a, b| b.0.cmp(&a.0));
    for (pos, entry) in insertions {
        wins.insert(pos.min(wins.len()), entry);
    }
    wins
}

/// Windows by last use, newest first (root owners).
static RECENT: Mutex<Vec<i64>> = Mutex::new(Vec::new());
/// A session is on: the next Tab steps instead of listing the windows again.
static OPEN: AtomicBool = AtomicBool::new(false);

fn hwnd(h: i64) -> HWND {
    HWND(h as isize as *mut core::ffi::c_void)
}

fn foreground() -> i64 {
    unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) }.0 as i64
}

/// At start: the windows' stacking order stands in for the order they were used in.
pub fn start() {
    *RECENT.lock() = apps_enum::enumerate_windows().iter().map(|w| w.hwnd.0 as i64).collect();
}

pub fn note_foreground() {
    let fg = foreground();
    if fg != 0 {
        let mut r = RECENT.lock();
        r.retain(|h| *h != fg);
        r.insert(0, fg);
        r.truncate(128);
    }
}

pub fn closed() {
    OPEN.store(false, Ordering::SeqCst);
}

/// Off the UI thread: the windows to show when `key` opens the switcher.
pub fn opening(key: AltKey) -> Option<Vec<Win>> {
    if !matches!(key, AltKey::Tab { .. }) || OPEN.swap(true, Ordering::SeqCst) {
        return None;
    }
    note_foreground();
    let fg = foreground();
    let wins = apps_enum::list_apps()
        .into_iter()
        .flat_map(|a| {
            a.windows.into_iter().map(move |w| Win {
                active: w.hwnd == fg,
                hwnd: w.hwnd,
                title: w.title,
                icon: a.icon_key.clone(),
                minimized: w.is_minimized,
                group: Vec::new(),
                group_icons: Vec::new(),
            })
        })
        .collect();
    let ordered = by_recent(wins, &RECENT.lock());
    let mut candidates = Vec::new();
    for (index, w) in ordered.iter().enumerate() {
        if w.minimized {
            continue;
        }
        let h = hwnd(w.hwnd);
        if unsafe { IsZoomed(h).as_bool() } {
            continue;
        }
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(h, &mut rect) }.is_ok() {
            let mon = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY) };
            candidates.push(SnapCandidate { index, monitor: mon.0 as isize, rect });
        }
    }
    let groups = detect_snap_groups(&candidates, |mon| {
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { GetMonitorInfoW(HMONITOR(mon as *mut core::ffi::c_void), &mut info).as_bool() }.then_some(info.rcWork)
    });
    Some(with_snap_groups(ordered, groups))
}

fn by_recent(mut wins: Vec<Win>, recent: &[i64]) -> Vec<Win> {
    wins.sort_by_key(|w| recent.iter().position(|h| *h == w.hwnd).unwrap_or(usize::MAX));
    wins
}

/// The first selection: past the window in front, the last one backwards.
fn first(wins: &[Win], back: bool) -> usize {
    match (back, wins.first()) {
        (true, _) => wins.len().saturating_sub(1),
        (false, Some(w)) if w.active && wins.len() > 1 => 1,
        _ => 0,
    }
}

/// Bring `h` forward: a minimized one out of its dock icon, else the window (or the dialog it waits on).
pub fn switch_to(h: i64, icon: Option<[i32; 4]>) {
    let _ = std::thread::Builder::new().name("lucent-switch".into()).spawn(move || {
        win_key::may_take_foreground();
        if unsafe { IsIconic(hwnd(h)) }.as_bool() {
            if let Err(e) = genie::activate_window(h, icon) {
                eprintln!("lucent-obsidian: switcher: {e}");
            }
        } else {
            apps_enum::focus(unsafe { GetLastActivePopup(hwnd(h)) });
        }
    });
}

/// Bring all windows in a Windows 11 Snap Group forward together in Z-order (#321).
pub fn switch_to_group(hwnds: Vec<i64>) {
    if hwnds.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new().name("lucent-switch-group".into()).spawn(move || {
        win_key::may_take_foreground();
        for &h in hwnds.iter().rev() {
            let w = hwnd(h);
            if unsafe { IsIconic(w) }.as_bool() {
                apps_enum::restore_window(w);
            }
            apps_enum::focus(unsafe { GetLastActivePopup(w) });
        }
    });
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Grid {
    cols: usize,
    rows: usize,
    cell: (f32, f32),
}

impl Grid {
    /// The largest cells that let `n` windows fit in `max` (CSS px), in even rows. Past the smallest ones the grid stops
    /// at what fits: the least recently used windows are left out.
    fn new(n: usize, max: (f32, f32)) -> Grid {
        let mut out = Grid::default();
        for k in [1.0f32, 0.85, 0.7, 0.55, 0.42] {
            let cell = ((THUMB.0 * k).round() + 2.0 * PAD, (THUMB.1 * k).round() + HEAD + 2.0 * PAD);
            let fit = |room: f32, c: f32| (((room - 2.0 * EDGE + GAP) / (c + GAP)) as usize).max(1);
            let (cols, most) = (fit(max.0, cell.0).min(n.max(1)), fit(max.1, cell.1));
            let rows = n.max(1).div_ceil(cols);
            if rows <= most {
                return Grid { cols: n.max(1).div_ceil(rows), rows, cell };
            }
            out = Grid { cols, rows: most, cell };
        }
        out
    }

    fn size(&self) -> (f32, f32) {
        let side = |n: usize, c: f32| n as f32 * (c + GAP) - GAP + 2.0 * EDGE;
        (side(self.cols, self.cell.0), side(self.rows, self.cell.1))
    }

    /// Cell `i` of `n` in the card at `card`; a short last row is centred.
    fn cell_rect(&self, card: [f32; 4], i: usize, n: usize, rtl: bool) -> [f32; 4] {
        let (row, col) = (i / self.cols, i % self.cols);
        let in_row = (n - row * self.cols).min(self.cols);
        let col = if rtl { in_row - 1 - col } else { col };
        let left = (self.cols - in_row) as f32 * (self.cell.0 + GAP) / 2.0;
        [card[0] + EDGE + left + col as f32 * (self.cell.0 + GAP), card[1] + EDGE + row as f32 * (self.cell.1 + GAP), self.cell.0, self.cell.1]
    }
}

/// The pointer really moved (a hand resting on the mouse trembles by a few px): then it takes the selection from the keys.
fn moved_away(from: Option<(i32, i32)>, now: Option<(i32, i32)>) -> bool {
    now.is_some_and(|n| from.is_none_or(|f| (n.0 - f.0).abs().max((n.1 - f.1).abs()) > HOVER_PX))
}

/// The close cross of a cell: top-left, over its app icon (top-right in right-to-left).
fn cross_box(c: [f32; 4], rtl: bool) -> [f32; 4] {
    let cy = c[1] + PAD + HEAD / 2.0 - 4.0;
    let x = if rtl { c[0] + c[2] - PAD - 20.0 } else { c[0] + PAD - 2.0 };
    [x, cy - 11.0, 22.0, 22.0]
}

fn thumb_box(c: [f32; 4]) -> [f32; 4] {
    [c[0] + PAD, c[1] + PAD + HEAD, c[2] - 2.0 * PAD, c[3] - 2.0 * PAD - HEAD]
}

pub struct Switcher {
    pub panel: Panel,
    /// Built hidden from screen capture (the docks' live glass must not see it).
    pub excluded: bool,
    wins: Vec<Win>,
    sel: usize,
    grid: Grid,
    rtl: bool,
    open: bool,
    /// When the card shows, then when to check that Alt is still held.
    pub due: Option<Instant>,
    released: bool,
    /// Where the pointer was when it opened or a key last moved the selection: it selects only once it moves away from
    /// there.
    cursor: Option<(i32, i32)>,
}

impl Switcher {
    pub fn new(event_loop: &ActiveEventLoop, gpus: &mut Vec<Gpu>, lang: Lang, excluded: bool) -> Result<Switcher, String> {
        let panel = Panel::new(event_loop, gpus, (0, 0), Grid::new(1, (800.0, 600.0)).size(), RADIUS, lang, "LucentObsidianSwitcher", excluded)?;
        Ok(Switcher { panel, excluded, wins: Vec::new(), sel: 0, grid: Grid::default(), rtl: false, open: false, due: None, released: false, cursor: None })
    }

    /// An arrow key: columns follow the reading direction.
    pub fn arrow(&mut self, x: i8, y: i8) {
        let x = if self.rtl { -x } else { x };
        self.step(x as isize + y as isize * self.grid.cols.max(1) as isize);
    }

    pub fn open(&mut self, mut wins: Vec<Win>, back: bool) {
        self.close();
        // Always the main screen: following the active window made the card jump from screen to screen.
        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let Some((work, _)) = overlay::areas(monitor).filter(|_| !wins.is_empty()) else { return };
        let (mut dpi, mut y) = (96u32, 96u32);
        let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut y) };
        let s = dpi as f64 / 96.0;
        let squeeze = lucent_core::win32::stretch::over(&work);
        let (w, h) = ((work.right - work.left) as f64 / (s * squeeze), (work.bottom - work.top) as f64 / s);
        self.grid = Grid::new(wins.len(), (w as f32 * 0.9, h as f32 * 0.86));
        wins.truncate(self.grid.cols * self.grid.rows);
        self.sel = first(&wins, back);
        self.wins = wins;
        self.panel.scale = s;
        self.panel.card = self.grid.size();
        self.panel.place(centred(work, self.panel.card, (s * squeeze, s)));
        self.cursor = overlay::cursor();
        self.open = true;
        self.released = false;
        OPEN.store(true, Ordering::SeqCst);
        self.due = Some(Instant::now() + DELAY);
    }

    pub fn close(&mut self) {
        if self.panel.shown {
            let _ = window_previews::show_live(self.panel.hwnd.0 as isize, (self.panel.sx(), self.panel.scale), Vec::new());
        }
        self.panel.hide();
        self.open = false;
        self.due = None;
        closed();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The window (or Snap Group member list) to switch to; None when nothing changes.
    pub fn commit(&mut self) -> Option<Vec<i64>> {
        let pick = self.wins.get(self.sel).filter(|w| self.open && (!w.active || !w.group.is_empty())).map(|w| {
            if w.group.len() >= 2 { w.group.clone() } else { vec![w.hwnd] }
        });
        self.close();
        pick
    }

    pub fn step(&mut self, by: isize) {
        if self.open {
            sfx::play(Sfx::Step);
            self.sel = (self.sel as isize + by).rem_euclid(self.wins.len() as isize) as usize;
            self.cursor = overlay::cursor();
            self.panel.redraw();
        }
    }

    /// True when the card must be drawn and revealed now. Afterwards it only checks that Alt is still held: its release
    /// is missed when an elevated window comes to the front.
    pub fn tick(&mut self, now: Instant) -> bool {
        if !self.open || self.due.is_none_or(|d| now < d) {
            return false;
        }
        self.due = Some(now + Duration::from_millis(100));
        // Over an administrator app the key state reads 0, and that helper misses no release.
        let held = admin_keys::active() || unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } as u16 & 0x8000 != 0;
        if !held && std::mem::replace(&mut self.released, true) {
            self.close();
            return false;
        }
        // Drawn before it is on screen: a window keeps its last picture, here the previous Alt+Tab.
        !std::mem::replace(&mut self.panel.shown, true)
    }

    pub fn reveal(&mut self) {
        overlay::show_no_activate(self.panel.hwnd);
        let (card, n) = (self.panel.card_rect(), self.wins.len());
        let mut items = Vec::new();
        for i in 0..n {
            let w = &self.wins[i];
            if w.minimized {
                continue;
            }
            let b = thumb_box(self.grid.cell_rect(card, i, n, self.rtl));
            if w.group.len() >= 2 {
                // Split live DWM previews side by side inside the Snap Group cell.
                let count = w.group.len().min(3);
                let gap = 4.0;
                let sub_w = (b[2] - gap * (count - 1) as f32) / count as f32;
                for (k, &gh) in w.group.iter().take(count).enumerate() {
                    let sb = [b[0] + k as f32 * (sub_w + gap), b[1], sub_w, b[3]];
                    items.push((gh, sb.map(f64::from)));
                }
            } else {
                items.push((w.hwnd, b.map(f64::from)));
            }
        }
        if let Err(e) = window_previews::show_live(self.panel.hwnd.0 as isize, (self.panel.sx(), self.panel.scale), items) {
            eprintln!("lucent-obsidian: switcher previews: {e}");
        }
        self.panel.redraw();
    }

    /// Pointer/touch input; the window (or Snap Group) a click/tap picked.
    pub fn window_event(&mut self, event: WindowEvent, hover: bool) -> Option<Vec<i64>> {
        if let WindowEvent::ScaleFactorChanged { .. } = event {
            // Already sized for its monitor (`open`); Windows' suggested size loses to a second placement.
            self.panel.place(self.panel.pos);
            return None;
        }
        self.panel.window_event(&event, None);
        if !self.open {
            return None;
        }
        let (card, n) = (self.panel.card_rect(), self.wins.len());
        let hit = (0..n).find(|&i| inside(self.grid.cell_rect(card, i, n, self.rtl), self.panel.input.cursor));
        match event {
            WindowEvent::CursorMoved { .. } => {
                if let Some(i) = hit.filter(|i| hover && moved_away(self.cursor, overlay::cursor()) && *i != self.sel) {
                    self.sel = i;
                    // The mouse leads now: no threshold from one window to the next.
                    self.cursor = None;
                    self.panel.redraw();
                }
                None
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                let i = hit?;
                // The cross closes that window; the card stays open on the others.
                // Only the selected cell shows one (not for Snap Group summary cards).
                if i == self.sel && self.wins[i].group.is_empty() && inside(cross_box(self.grid.cell_rect(card, i, n, self.rtl), self.rtl), self.panel.input.cursor) {
                    self.close_at(i);
                    return None;
                }
                self.sel = i;
                self.commit()
            }
            WindowEvent::Touch(touch) if touch.phase == TouchPhase::Ended => {
                let i = hit?;
                self.sel = i;
                self.commit()
            }
            _ => None,
        }
    }

    /// Close window `i` (as its own close button would: it may still ask to save) and drop it from the card.
    fn close_at(&mut self, i: usize) {
        let w = self.wins.remove(i);
        if let Err(e) = apps_enum::close_window(w.hwnd) {
            eprintln!("lucent-obsidian: switcher close: {e}");
        }
        if self.wins.is_empty() {
            self.close();
            return;
        }
        self.sel = self.sel.min(self.wins.len() - 1);
        self.reveal();
    }

    /// Returns the icons still to load.
    pub fn draw(&mut self, style: &Style, data: &Data) -> Vec<String> {
        self.rtl = style.lang.is_rtl();
        let (wins, grid, sel, rtl) = (&self.wins, self.grid, self.sel, self.rtl);
        let frame = self.panel.draw(style, data, |ui, card| {
            let (text, muted, accent, fill, track) = (ui.t().text, ui.t().muted, ui.t().accent, ui.t().card_hover, ui.t().card);
            for (i, w) in wins.iter().enumerate() {
                let c = grid.cell_rect(card, i, wins.len(), rtl);
                if i == sel {
                    ui.quad(Quad::new(c[0], c[1], c[2], c[3], fill).radius(RADIUS - EDGE).border(2.0, accent));
                }
                let cy = c[1] + PAD + HEAD / 2.0 - 4.0;
                let mut lead = 26.0;
                if w.group.len() >= 2 {
                    for (k, ic) in w.group_icons.iter().take(2).enumerate() {
                        ui.app_icon(ic, [ui.at(c, PAD + k as f32 * 14.0, 16.0), cy - 8.0, 16.0, 16.0]);
                    }
                    lead = 36.0;
                } else if i == sel {
                    // The selected window shows its close cross where its icon sits.
                    let x = cross_box(c, rtl);
                    ui.quad(Quad::new(x[0], x[1], x[2], x[3], track).radius(x[3] / 2.0));
                    ui.glyph('', 10.0, x[0] + x[2] / 2.0, x[1] + x[3] / 2.0, text);
                } else {
                    ui.app_icon(&w.icon, [ui.at(c, PAD, 18.0), cy - 9.0, 18.0, 18.0]);
                }
                let tw = c[2] - 2.0 * PAD - lead;
                ui.label(&w.title, 12.5, if i == sel { 600 } else { 400 }, ui.at(c, PAD + lead, tw), tw, cy, Align::Start, if i == sel { text } else { muted });
                // Live previews are composited over this box; a minimized window has none.
                if w.minimized {
                    let b = thumb_box(c);
                    ui.quad(Quad::new(b[0], b[1], b[2], b[3], track).radius(6.0));
                    let e = (b[3] * 0.4).min(56.0);
                    ui.app_icon(&w.icon, [b[0] + (b[2] - e) / 2.0, b[1] + (b[3] - e) / 2.0, e, e]);
                }
            }
        });
        frame.icons
    }
}

impl Drop for Switcher {
    fn drop(&mut self) {
        self.close();
    }
}

fn centred(work: RECT, card: (f32, f32), s: (f64, f64)) -> (i32, i32) {
    let (w, h) = ((card.0 as f64 * s.0) as i32, (card.1 as f64 * s.1) as i32);
    ((work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(hwnd: i64, active: bool) -> Win {
        Win { hwnd, title: String::new(), icon: String::new(), minimized: false, active, group: Vec::new(), group_icons: Vec::new() }
    }

    #[test]
    fn snap_groups_detect_tiled_pairs_and_quadrants_and_reject_overlaps() {
        let work = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        // 2-up horizontal split (50/50)
        let two_up = vec![
            SnapCandidate { index: 0, monitor: 1, rect: RECT { left: 0, top: 0, right: 960, bottom: 1040 } },
            SnapCandidate { index: 1, monitor: 1, rect: RECT { left: 960, top: 0, right: 1920, bottom: 1040 } },
        ];
        assert_eq!(detect_snap_groups(&two_up, |_| Some(work)), vec![vec![0, 1]]);

        // 4-quadrant snap layout
        let quads = vec![
            SnapCandidate { index: 0, monitor: 1, rect: RECT { left: 0, top: 0, right: 960, bottom: 520 } },
            SnapCandidate { index: 1, monitor: 1, rect: RECT { left: 960, top: 0, right: 1920, bottom: 520 } },
            SnapCandidate { index: 2, monitor: 1, rect: RECT { left: 0, top: 520, right: 960, bottom: 1040 } },
            SnapCandidate { index: 3, monitor: 1, rect: RECT { left: 960, top: 520, right: 1920, bottom: 1040 } },
        ];
        assert_eq!(detect_snap_groups(&quads, |_| Some(work)), vec![vec![0, 1, 2, 3]]);

        // Overlapping non-snapped windows are rejected
        let overlap = vec![
            SnapCandidate { index: 0, monitor: 1, rect: RECT { left: 100, top: 100, right: 1300, bottom: 900 } },
            SnapCandidate { index: 1, monitor: 1, rect: RECT { left: 400, top: 150, right: 1600, bottom: 950 } },
        ];
        assert!(detect_snap_groups(&overlap, |_| Some(work)).is_empty());

        // Synthetic Snap Group entry inserts cleanly right after its first member
        let wins = vec![
            Win { title: "Edge".into(), icon: "edge".into(), ..win(10, true) },
            Win { title: "Code".into(), icon: "code".into(), ..win(20, false) },
        ];
        let out = with_snap_groups(wins, vec![vec![0, 1]]);
        assert_eq!(out.len(), 3);
        assert_eq!(out[1].group, vec![10, 20]);
        assert_eq!(out[1].title, "Edge + Code");
    }

    #[test]
    fn the_last_used_window_is_one_tab_away() {
        let wins = by_recent(vec![win(1, false), win(2, false), win(3, true), win(4, false)], &[3, 9, 1, 2]);
        assert_eq!(wins.iter().map(|w| w.hwnd).collect::<Vec<_>>(), [3, 1, 2, 4]);
        assert_eq!((first(&wins, false), first(&wins, true)), (1, 3));
        // From the desktop the most recent window is the first pick; alone, a window is its own.
        assert_eq!(first(&[win(1, false), win(2, false)], false), 0);
        assert_eq!((first(&[win(1, true)], false), first(&[], true)), (0, 0));
    }

    #[test]
    fn every_count_fits_the_screen() {
        for max in [(1728.0, 890.0), (2304.0, 1200.0), (1150.0, 590.0)] {
            for n in 1..=60 {
                let g = Grid::new(n, max);
                let (w, h) = g.size();
                assert!(w <= max.0 && h <= max.1, "{n} windows in {max:?}: {w}x{h}");
                assert!(g.cols * g.rows >= n.min(30), "{n} windows in {max:?}: {g:?}");
            }
        }
        // Even rows, the short one centred.
        let g = Grid::new(8, (1728.0, 890.0));
        assert_eq!((g.cols, g.rows), (4, 2));
        let g = Grid { cols: 3, rows: 2, cell: (100.0, 80.0) };
        assert_eq!(g.cell_rect([0.0; 4], 3, 4, false)[0], EDGE + 100.0 + GAP);
        assert!(g.cell_rect([0.0; 4], 0, 4, true)[0] > g.cell_rect([0.0; 4], 1, 4, true)[0]);
    }

    #[test]
    fn a_trembling_pointer_leaves_the_selection_to_the_keys() {
        assert!(!moved_away(Some((100, 100)), Some((100, 100))));
        assert!(!moved_away(Some((100, 100)), Some((104, 97))));
        assert!(moved_away(Some((100, 100)), Some((100, 120))));
        assert!(moved_away(None, Some((1, 1))) && !moved_away(None, None));
    }

    #[test]
    fn the_cross_sits_in_the_top_start_corner_inside_its_cell() {
        let c = [100.0, 50.0, 268.0, 196.0];
        let (l, r) = (cross_box(c, false), cross_box(c, true));
        assert!(l[0] >= c[0] && l[1] >= c[1] && l[1] + l[3] <= thumb_box(c)[1], "above the preview, left");
        assert!(r[0] + r[2] <= c[0] + c[2] && r[0] > c[0] + c[2] / 2.0, "right to left: the right corner");
    }
}
