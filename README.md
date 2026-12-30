# Lucent Obsidian (Cerbie77 Fork)

A native Rust glass taskbar replacement for Windows 10 and 11 (x64). This is a fork of [Ayoub-Yone/Lucent-Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) (the Rust rewrite of [Lucent](https://github.com/Ayoub-Yone/Lucent)): no WebView and no browser engine in the bar (only the optional full-screen music player, Lucent Stage, opens WebView2 for video playback and closes it when dismissed).

## Download

- **This fork (`v3.0.51`):** grab the installer from **[Releases](https://github.com/Cerbie77/Lucent-Obsidian/releases)** (or **[GitHub Actions](https://github.com/Cerbie77/Lucent-Obsidian/actions)** artifacts).
- **Upstream original:** [Ayoub-Yone/Lucent-Obsidian releases](https://github.com/Ayoub-Yone/Lucent-Obsidian/releases/latest) (does not include this fork's changes).

1. Download `LucentObsidian_<version>_x64-setup.exe`.
2. Run it. Because the installer is unsigned, Windows SmartScreen may prompt you: click **More info**, then **Run anyway**.
3. The bar appears on your screen edge. Press **Ctrl + Alt + Shift + R** at any time to restore the Windows taskbar immediately.

![The music player pulled off the bar, with live lyrics](docs/player.jpg)

## What It Does

- **Apps & taskbar replacement:** Pinned and running apps, optional separate Chromium browser profiles, window previews, jump lists, per-app volume scrolling, drag-and-drop pinning (`.lnk`, `.url`, `.exe`, folders), drag-to-pin tray icons from Hidden Icons, and multi-monitor bars on any screen edge (top, bottom, left, or right) with configurable edge offset.
- **Music & Lucent Stage:** Live cover-art colors and music wave on the bar, detachable floating mini player with synced lyrics, and **Lucent Stage** (full-screen or behind-desktop-icons wallpaper mode) with music video playback, timed lyrics, a movable/stretchable glass clock, and queue list.
- **71 built-in widgets:** Search, Calendar (with one-click **Join** buttons for online meetings), Day Timeline, Clock & World Clocks, Weather, Prayer Times, Todos, Quick Notes, Pomodoro (with auto Do Not Disturb during focus rounds), Stopwatch, Clipboard History (plain-text entries, live search filter, hover URL quick-open), File Shelf, App Folders, **Divider**, **Spacer**, and **Custom Command** widgets, Virtual Desktops, Gaming Hub, Trending, System stats (CPU, RAM, GPU, temperature, network, per-drive Free Storage with low-space warnings), Volume (with per-app audio output selector), Microphone, Brightness (animated filling tile, wheel step & monitor renaming), Wi-Fi (with signal percentages & dBm), Bluetooth & Device Batteries (with connected battery percentages), Notifications, AI Chat, AI Usage, Revenue/Social/Developer tiles, and more.
- **Power & quick controls:** Start menu with custom tiles, quick switches (Wi-Fi, Bluetooth, Hotspot, Do Not Disturb, Eco mode, Clear mode), and a Power menu with Lock, Sleep, Restart, Shut down, **scheduled shutdown/restart timers (15 min, 30 min, 1 hr)**, 5-minute and 1-minute toast warnings, and live countdown cancellation.
- **Customization:** Thirteen glass, stone, and solid themes, custom bar colors or gradients, six icon styles, custom image/GIF Start button and app icons, adaptive contrast over bright backdrops, and right-to-left layout support across 17 languages.
- **Games & efficiency:** Hides behind fullscreen apps and games (keeping secondary monitors visible when enabled), trims memory while gaming, supports Eco mode, and skips GPU work when the desktop is idle.
- **Dictation (optional, off by default):** Global hotkey voice-to-text using your own local (e.g., Ollama/Whisper) or configured transcription endpoint.

![The themes of Lucent Obsidian](docs/themes.jpg)

### Built-In AI Theme Wallpapers

Six **4K UHD (`3840×2160`)** progressive `4:4:4` JPEG wallpapers (`2.44 MB` total, debanded and TPDF-dithered for OLED/HDR displays) ship in `$INSTDIR\wallpapers\` and appear in **Settings > Wallpaper > Built-In AI Theme Wallpapers**:

| Liquid Glass | Obsidian | Cobalt |
| :---: | :---: | :---: |
| ![Liquid Glass wallpaper](crates/lucent-app/assets/wallpapers/01-liquid-glass.jpg) | ![Obsidian wallpaper](crates/lucent-app/assets/wallpapers/02-obsidian.jpg) | ![Cobalt wallpaper](crates/lucent-app/assets/wallpapers/03-cobalt.jpg) |

| Purple | Teal | Frost |
| :---: | :---: | :---: |
| ![Purple wallpaper](crates/lucent-app/assets/wallpapers/04-purple.jpg) | ![Teal wallpaper](crates/lucent-app/assets/wallpapers/05-teal.jpg) | ![Frost wallpaper](crates/lucent-app/assets/wallpapers/06-frost.jpg) |

### Recent Releases Breakdown

| Release | Date | Highlights | CI Tests |
| --- | --- | --- | --- |
| **[v3.0.51](https://github.com/Cerbie77/Lucent-Obsidian/releases/tag/v3.0.51)** *(Latest)* | 2026-12-30 | Fixed **Apply Generated Wallpaper Automatically** stale pre-await read & Settings `out.frame.acts` dispatch ordering, plus clearer saved-only status/hint | 819 expected |
| **[v3.0.50](https://github.com/Cerbie77/Lucent-Obsidian/releases/tag/v3.0.50)** | 2026-12-30 | Upgraded all 6 built-in AI theme wallpapers from over-compressed `1344×756` (`0.39 MB`) to **`3840×2160` 4K UHD** `4:4:4` (`2.44 MB`) with debanding, specular sharpening, and OLED TPDF dither | 819 expected |
| **[v3.0.49](https://github.com/Cerbie77/Lucent-Obsidian/releases/tag/v3.0.49)** | 2026-12-30 | Zero-flash native taskbar cloak (`WS_EX_LAYERED` + `LWA_ALPHA = 0`) and `EVENT_OBJECT_SHOW` sentinel hook with crash-safe `taskbar_state.json` recovery | 819 passed, 0 failed |
| **[v3.0.48](https://github.com/Cerbie77/Lucent-Obsidian/releases/tag/v3.0.48)** | 2026-12-29 | Ported upstream **v3.0.36** (`bf62133`): animated Brightness tile & wheel step, per-app audio output selector (#313), dual-GPU glass auto-restart (#336), preview hover dismissal (#332/#335), maximized open-size fix, GitHub heatmap fill (#276), ChatGPT plan casing | 816 passed, 0 failed |
| **[v3.0.47](https://github.com/Cerbie77/Lucent-Obsidian/releases/tag/v3.0.47)** | 2026-12-29 | Hide Apps from Start/Search (#330), Hide Overflow Tray Icons (#265), Hidden Apps & Tray Icons manager, Custom Bar Text Color (#48) | 807 passed, 0 failed |
| **[v3.0.46](https://github.com/Cerbie77/Lucent-Obsidian/releases/tag/v3.0.46)** | 2026-12-29 | 6 bundled AI-generated 16:9 theme wallpapers installed to `$INSTDIR\wallpapers\` | 806 passed, 0 failed |
| **[v3.0.45](https://github.com/Cerbie77/Lucent-Obsidian/releases/tag/v3.0.45)** | 2026-12-29 | Update toast delivery fix (`about_to_wait()` flush), 15-min polling, `30s` to `300s` error backoff, beta channel immediate re-check | 806 passed, 0 failed |

> **Upstream sync status:** Includes upstream fixes and features from [Ayoub-Yone/Lucent-Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) through **`v3.0.36` (`bf62133`)**. Upstream `3.0.35` (`e845d8b`, requires `win32/like.rs`) was skipped because that feature is not in this fork. Five upstream PRs are open and clean (`#340`–`#344`).

## All Improvements & Fixes in This Fork (`v3.0.51`)

Built on top of upstream **v3.0.30** (`d78f438`), including ported fixes and features through upstream **v3.0.36** (`bf62133`). See **[CHANGELOG.md](CHANGELOG.md)** for full file-by-file details.

### New Features
- **Zero-Flash Native Taskbar Cloak**: adds an `EVENT_OBJECT_SHOW` sentinel hook with zero-allocation class filtering and reversible `WS_EX_LAYERED | WS_EX_TRANSPARENT` (`LWA_ALPHA = 0`) cloaking while `completely_hidden` is active, preventing 1-frame Windows taskbar flashes on monitor wake, Start, or Explorer restarts (fully crash-safe via `taskbar_state.json`).
- **Animated Brightness Tile, Wheel Step & Per-App Audio Output** *(upstream v3.0.36, #313)*: small Brightness tile fills smoothly with a rotating sun icon, adds **Brightness Wheel Step** (`1%` to `20%`) and inline monitor renaming, and adds a per-app audio output selector (**Follow System Default** or any output device) inside the Volume card.
- **Hide Apps & Overflow Tray Icons** *(upstream #330, #265)*: hide unwanted apps from Start/Search and clutter from the Hidden Icons overflow popup (`^`), and unhide them anytime under **Settings > Dock & Taskbar > Hidden Apps & Tray Icons**.
- **Custom Bar Text Color** *(upstream #48)*: optional hex override (**Custom Bar Text Color (Hex)** under **Liquid Glass > Look & Glass**) to customize dock text color cleanly on any theme.
- **Built-In AI Theme Wallpapers**: generated and bundled 6 cohesive **4K UHD (`3840×2160`)** theme wallpapers (**Liquid Glass**, **Obsidian**, **Cobalt**, **Purple**, **Teal**, and **Frost**, `2.44 MB` total, progressive `4:4:4` JPEG, debanded and TPDF-dithered for ultrawide/OLED displays) installed to `$INSTDIR\wallpapers\` and ready to pick in **Settings > Wallpaper > Built-In AI Theme Wallpapers**.
- **In-App AI Wallpaper Generator**: generate theme-matched wallpapers directly inside **Settings > Wallpaper** using **Gemini Imagen** (reuses your existing Gemini key), **OpenAI**, **Local Stable Diffusion WebUI / Forge**, or any **Custom** OpenAI-compatible endpoint. Prompts automatically harmonize with your active theme's colors and light/dark mood, support 5 style presets plus optional scene detail, save into `Pictures\Lucent Wallpapers\`, and optionally apply immediately to the chosen monitor.
- **Solid Bar Under Maximized Windows** *(upstream #241)*: optional toggle turns live glass solid when a maximized window shares the screen and skips redundant backdrop redraws while solid.
- **Toggle Bar Visibility Hotkey** *(upstream #264)*: configurable global shortcut (`Off`, `Ctrl + Alt + H`, `Ctrl + Alt + B`, `F9`) with taken-shortcut warning to toggle bar visibility without stranding the bar.
- **Pull-to-Unpin Tray Icons** *(upstream `abd7341`)*: drag a pinned tray icon away from the bar to unpin it while keeping left/right edge-drop anchoring.
- **Multiple Calendar Feeds** *(upstream #322)*: new iCal/webcal feeds merge with saved feeds (space-, comma-, or newline-separated, preserving commas inside URLs).
- **Bluetooth Battery Caching & Dual-Mode Dedup** *(upstream #302)*: caches GATT battery readings and merges duplicate Classic/LE Bluetooth nodes to show accurate percentages on connected devices.
- **Divider widget** *(upstream #284)*: subtle hairline separator (`divider`, `Span::Auto`, 14 px wide) under **Utilities**; vertical on top/bottom bars, horizontal on side bars.
- **Spacer widget**: blank gap widget (`spacer`, `1x1`, `2x1`, `3x1`) under **Utilities** to push icon and widget groups apart.
- **Custom Command widget**: run any PowerShell command (`command`, `1x1`, `2x1`, `3x1`, `CATALOG` count now `71`) under **Developer** on a 5 s to 5 min interval with `CREATE_NO_WINDOW`, a 5 s timeout, and a 16 KB stdout cap, displaying JSON `{ label, value, color, progress }` or the first non-empty line. Clicking opens a flyout with full output, elapsed age, errors, **Run now**, and options.
- **Window snap menu**: right-clicking a running dock app adds **Snap left**, **Snap right**, **Snap top**, **Snap bottom**, **Maximize**, **Center**, and **Move to next monitor** actions targeting the monitor work area.
- **Search palette power timers**: type `shutdown in 30 min`, `restart in 15`, or `cancel timer` in Search with confirmation before scheduling.
- **Scheduled shutdown, restart & sleep timers** *(extends upstream #289)*: Power menu options for **Shut down / Restart in 15 min, 30 min, or 1 hr** (`shutdown.exe /s|/r /t <secs>`), **Cancel timer** (`shutdown.exe /a`) with a live remaining countdown, toast warnings at 5 min and 1 min remaining, plus `sleep in N min` via Search.
- **Content width, Icon spacing & flex Spacer**: adds **`Content Width / Spacing`** (`60%` to `200%`, scaling widget tile widths, compact metric padding/gaps, app slot padding, and bar padding/gaps without changing bar height) and **`Icon Spacing`** (`0 px` to `24 px`) sliders inside **Liquid Glass > Size & Scaling**, safely clamps **`App Icon Size`** (`70%` to `130%`) so the running dot never clips the bar edge, and expands **Spacer** widgets on full-width/adaptive bars (`full_bar()`) so trailing items (like **Clock**) sit flush against the right edge of ultrawide monitors.
- **Bluetooth battery percentage** *(upstream #302)*: connected devices in the Bluetooth device list display color-coded battery percentages when Windows reports a level.
- **Wi-Fi signal percentage**: available Wi-Fi networks in the Wi-Fi list display color-coded signal percentages.
- **Opt-in separate browser profiles** *(upstream #286)*: new **Separate browser profiles** setting (off by default to preserve existing pins) splits Chromium profile AUMIDs (e.g. `Chrome.Profile2`, `MSEdge.UserData.Profile1`) into distinct taskbar icons.
- **Calendar Join meeting button**: agenda rows containing Zoom, Teams, Google Meet, Webex, Whereby, Jitsi, or GoToMeeting links show a one-click **Join** pill button.
- **Clipboard quick-open, copy & live search**: single-line `http://` and `https://` entries show a hover **Open** button, text rows include a hover **Copy** button (copy without pasting immediately), and the flyout includes a live search filter (`Escape` clears first, then closes).
- **Free Storage per-drive picker**: choose any detected fixed drive (`System`, `C:`, `D:`, ...) in widget options, with low-space (`< 10%`) warning highlighting.
- **Pomodoro auto Do Not Disturb**: automatically enables Do Not Disturb for focus rounds (when not already enabled) and turns it back off when paused, reset, or finished.
- **Diagnostics Markdown summary, DXGI display details & inline log tail**: adds `diagnostics::markdown_summary()` with a **Copy summary** button in **Settings > About > Diagnostics**, DXGI display details per monitor (connected GPU, bit depth, HDR/SDR, peak/min/full-frame nits), and the last 5 sanitized lines of `exit.log`.
- **Cursor Team Admin API & Kimi (Moonshot) balance (`accounts.rs`, `api_poller.rs`, `secrets.rs`, `settings.rs`)**: adds DPAPI-stored `cursor_api_key` (`POST https://api.cursor.com/teams/spend`, no personal `state.vscdb` scraping) and `kimi_api_key` (`GET https://api.moonshot.ai/v1/users/me/balance`, `#307`), wired into `api_poller.rs`.
- **LM Studio & BionicGPT / OpenAI-compatible local AI (`local_ai.rs`, `settings.rs`, `act.rs`)**: adds **Local AI server** selector (`Ollama`, `LM Studio`, `Bionic / OpenAI`), backend-specific URL placeholders (`http://127.0.0.1:1234/v1` vs `http://localhost:8080/v1`), optional DPAPI API key, live connection **Test** button, loaded `/v1/models` list, and **LM Studio** / **Docs** links instead of Ollama install UI.
- **Expanded Game Mode automation & controls**: adds auto Do Not Disturb with restore, deferred update toast popups, paused background widget polling, optional live glass capture suspend, frozen ambient animations, session duration exit summary toast, configurable leave grace slider (`0 ms` to `5000 ms`), Windows power plan preset switcher with restore, audio output device switcher with restore, custom `.exe` include/exclude lists, a right-click **Enable / Disable Game Mode** toggle, and active primary display HDR/bit-depth/Hz/nits plus live LibreHardwareMonitor GPU/fan/watt sensor readouts under **Settings > Gaming > Performance**.
- **App icon size, System Tray edge drag-and-drop & icon highlight toggles**: adds **`App icon size`** (`70%` to `130%`) and **`System tray edge`** (**With apps**, **Left edge**, **Right edge**) under **Settings > General** (dragging a System Tray icon to the far-left or far-right edge of the bar displays an accent drop bar and snaps the System Tray widget to that edge), plus **Icon hover highlight box**, **Start button rim / border highlight**, **App icon drop shadow**, and **Focused indicator glow** toggles under **Settings > Appearance**.
- **One-click pin on hover**: hovering any app in the Start menu (**All apps** rows, search results, or pinned tiles) or hovering a running app's taskbar preview card reveals quick **Pin to taskbar** and **Pin / Unpin Start** icon buttons so you can pin items without right-clicking.
- **Command Palette calculator, unit converter & Wi-Fi dBm**: Search (`Alt + Space`) now evaluates safe arithmetic (`2 + 3 * 4`, `sqrt(144)`, `2^10`) and unit conversions (`10 km to mi`, `32 f in c`, `2 gb to mb`) and copies results on Enter; the Wi-Fi list displays estimated RSSI in dBm alongside signal %.
- **Plugin SDK, workspaces, profiles, Mini-HUD & HDR glass**: adds `%APPDATA%\lucent-obsidian\plugins\<id>\manifest.json` discovery (**Settings > Advanced > Local widget plugins**), multi-monitor window layout **Save layout / Restore layout**, live **Context-aware profiles** editor under **Settings > Automations** (**+ Battery Eco**, **+ Night Desk**, **+ AC Perf**), an opt-in **Gaming Mini-HUD** strip in the Dynamic Notch (`game_mini_hud`), an HDR soft-shoulder tone-mapping knee in `glass.wgsl` (`set_hdr_knee`), bounded `WorkerPool`, **Copy / Paste preset JSON** shareable bundle buttons under **Settings > Modules**, and an opt-in local AI tool registry with confirmation flags.
- **Settings sub-menus, Title Case & screenshot default**: adds sub-menu pill bars across **Dock & Taskbar** (`Dock & Behavior` | `System & Shortcuts`), **Liquid Glass** (`Look & Glass` | `Size & Scaling` | `Icons & Capture` | `Start Menu`), **Gaming** (`Launcher` | `Performance`), **Widgets** (`Bar & Notch` | `Time & Weather` | `Quick Toggles`), and **AI Chat** (`Cloud & Routing` | `Local AI & Dictation`) with automatic search jumping; reorganizes duplicate and buried controls into clear cards; applies consistent Title Case across English headers and menu items; and enables **Show the Bar in Screenshots** (`screenshot_dock`) by default so fresh installs keep the bar visible in Print Screen, Win+Shift+S, and Snipping Tool.
- **Floating System Monitor pop-out & tear-off guard**: click the **Pop Out** button in the **System Monitor** flyout header (from `CPU`, `RAM`, `GPU`, `Net`, `Temp`, `Top CPU`, or `Top RAM`) to detach the full 400 px monitor as an always-on-top movable floating glass card centered on the dock's monitor (re-clicking raises it, close with **`×`** or right-click). Clicking any floating monitor tile toggles the full view, and accidental tear-offs of structural widgets are prevented (`PULL_OUT` `72 px`, pull start `24 px`). Automatically displays a live **Sensors** card when LibreHardwareMonitor / OpenHardwareMonitor is running (CPU/GPU temp, power W, fan RPM). Also added **System Monitor** (`cpu`) to **Desktop Widgets**.
- **Independent App Icon Size & full-width tray edge anchoring**: **App Icon Size** now scales only app icons without resizing System Tray icons, **System Tray Edge** (**Left Edge** / **Right Edge**) anchors flush to the actual screen edges on full-width bars even without a **Spacer** widget, and the edge drag-and-drop zone scales to `12%` of the bar width (`56..=220 px`).
- **Diagnostics active signal refresh rate & multi-monitor wrapping**: reads active signal refresh rates via `QueryDisplayConfig` (so VRR/HDR displays report their true active Hz instead of 60 Hz desktop mode), displays one monitor per row inside **Settings > About > Diagnostics**, and wraps long values and `exit.log` lines cleanly.
- **Node.js 24 CI & optional Authenticode signing**: upgrades GitHub Actions to `checkout@v7`, `upload-artifact@v7`, and `download-artifact@v8`, and adds optional `signtool.exe` Authenticode signing (`SIGNTOOL_PFX_B64`) in `scripts/build-release.ps1` and `.github/workflows/release.yml`.
- **Smart model routing (`chat.rs`, `settings.rs`)**: adds a pure zero-cost request router (`Off`, `Quality first`, `Local first`) with privacy-sensitive prompt detection (forcing local models when available), complexity escalation to top `ARENA` models at high effort, and unit tests.

### Performance
- **Zero wasted texture fetches on solid UI quads** *(ref upstream #291)*: `ui.wgsl` computes `dpdx`/`dpdy` once and branches with `textureSampleGrad`, cutting untextured rects, borders, dividers, and shadows from 3 samples per pixel to 0.
- **Faster glass composite shader** *(ref upstream #291)*: `glass.wgsl` skips `dropletPx` math (`tanh` + two `exp`) when idle and skips interior RGB prism and `clearTex` fetches when unneeded.
- **Shared HTTP clients**: cached `once_cell::sync::Lazy<reqwest::Client>` instances replace per-request TLS/pool setup across providers.
- **Reused Stage action worker**: fast Stage commands (play/pause, seek, volume drags) share one worker thread instead of spawning a new OS thread per event.
- **Lossless PNG asset optimization**: recompressed 42 embedded PNGs losslessly (pixel-identical RGBA verified), saving 88 KB.

### Bug Fixes
- **Left/right edge offset** *(upstream #303)*: `bar_rect()` now respects edge distance offset and padding on left and right bars.
- **Game mode on secondary monitors** *(upstream #282)*: other screens' bars no longer flash off during the game-leave grace window when focus moves to a non-game window.
- **Start menu click-through** *(upstream #290)*: clicking action buttons, close buttons, color swatches, chevrons, or remove badges consumes the click so it never launches the app underneath.
- **Lucent Stage WebView & JS**: disables browser accelerator keys (`F5`, `Ctrl+P`, `Ctrl+S`, `Ctrl+F`), pauses idle clock/video timers, fixes `storage` null crashes and `#seek` arrow double-seeking, guards `formatToParts` and `c.sync`, matches `title` + `artist` in `ahead()`, escapes CSS `url(...)`, and coalesces `resize` with `requestAnimationFrame`.
- **Google Trends RSS parsing**: unwraps `<![CDATA[...]]>`, decodes numeric XML entities (`&#...;` / `&#x...;`), and slices the UTF-16 registry buffer cleanly.
- **NSIS `/WIPEDATA` uninstall**: checks `HKLM` MSI `Lucent` in addition to `HKCU` before removing `%APPDATA%\lucent`.
- **Stale GPU list on switch**: clears `diag::GPUS` when switching GPU preference so **Settings > Advanced > GPU > In use** only lists the active adapter.
- **Windows notification banner z-order**: `raise_floats()` detects visible Windows toast banners (`Windows.UI.Core.CoreWindow` toast geometry, no `OpenProcess`) and yields behind them instead of covering them.
- **Scrollable Settings sidebar**: replaced `ui.clipped` with `ui.scroll` on the Settings left navigation list so **Advanced** and **About** are always reachable on shorter or high-DPI windows.
- **In-app update notifications, build number, beta channel & rollback**: shows **`build #N (SHA)`** in **Settings > About** and release notes, adds an opt-in **Include beta / pre-release updates** toggle, fires a one-click **Update now** toast, shows green indicator dots on the taskbar **Start** button / Settings version pill / **About** row, displays up to 20 lines of release notes, and provides a one-click **Roll back to vX.Y.Z** button.
- **Rust 2024 binding mode fix**: removed redundant `ref mut` inside `power::poll_warning()` so `lucent-core` compiles cleanly under edition 2024.
- **Upstream stability, tray, display & glass fixes** *(from `Ayoub-Yone/Lucent-Obsidian` `abd7341`, `78874cb`)*: adds `TaskbandHWND` proxy band to fix WinUI 3 `ITaskbarList::HrInit()` crashes (#337) and capture taskbar badges, reads SMTC playback/timeline state inside change events to prevent crashes (#317) and stop paused browser videos stealing media focus, fixes ultrawide preferred-mode squash (#312), fixes the black block under cards while music glow is active (#314), ignores invisible/cloaked/empty windows in `desktop_only` (#315), stops genie from revealing hidden bars (#300), excludes Steam tools like Aseprite (#298), holds game hide across native Start (#269) and multi-monitor leave grace (#282), adds full window-clamped tray tooltips (#301) and sharper small monochrome icons, aligns the 1x1 Brightness tile (#320), ignores stale `CursorMoved` previews (#287), adds panic-safe genie cleanup and GPU dimension clamps, and prioritizes low-level input hook threads.
- **Immediate update & system toast delivery**: starts `update::watch()` after bars exist, buffers incoming `UserEvent::Data` topics into `kept_data` when bars are temporarily empty, queues deferred update and system toasts (max 5, deduplicated) while unavailable/fullscreen/gaming and flushes them as soon as the bar is ready, and marks `bar.dirty = true` on update/hidden-bar data changes so the Start button green dot and bar notifications appear promptly without opening Settings.
- **Taskbar overlay badges & sleep-wake recovery** *(upstream #82, #240, #168, #184, #267)*: renders app overlay notification badges (such as Discord/WhatsApp unread counts) on dock icons via `TaskbandHWND`, and wakes the visibility watcher right after `sync_bars()` so bars recover immediately after sleep/wake or monitor resets.

### Security & Reliability
- **Updater hardening & rollback backup**: `BusyGuard` prevents `BUSY` from wedging on panic, 256 MiB chunk-loop download cap, `https://` enforcement outside `LUCENT_UPDATE_FEED`, SemVer numeric pre-release ordering (`alpha.2` < `alpha.10`), fork `FEED` URL (`Cerbie77/Lucent-Obsidian`), compile-time `LUCENT_UPDATE_PUBKEY` override for fork signing, and saving the last verified installer to `%LOCALAPPDATA%\lucent-obsidian\updates\` for rollback.
- **SQLite startup recovery**: switches to faster `PRAGMA quick_check`, avoids rebuilding on transient lock errors (`SQLITE_BUSY`), and cleans stale `.db.rebuild-wal` / `-shm` files.
- **Site icon SSRF & race protection**: blocks `localhost`, loopback, private, link-local, unspecified, and IPv4-mapped IPv6 targets (including redirects), and uses unique per-fetch `.part` temp files.
- **API poller bounds**: adds a 10 s `connect_timeout` and caps `send_json()` response reads at 8 MiB.

### CI & Build Hygiene
- **Automated GitHub Release workflow (`.github/workflows/release.yml`)**: builds, tests, computes SHA-256 notes, and publishes the NSIS installer automatically on `v*` tags or manual dispatch.
- **Informational Clippy check (`.github/workflows/build.yml`)**: runs `cargo clippy --workspace --exclude glyphon --all-targets` (`continue-on-error: true`) without blocking builds.
- **Release script portability (`scripts/build-release.ps1`)**: prefers a global `tauri` CLI when `-Sign` is passed before falling back to `npx --yes @tauri-apps/cli`, and accepts `-Repo` (default `Cerbie77/Lucent-Obsidian`).

## Good to Know

- **Requirements:** Windows 10 or 11, 64-bit. Live glass needs Windows 10 version 2004 or later; older builds fall back to a frosted surface.
- **Hiding the Windows taskbar:** Lucent Obsidian replaces the Windows taskbar when **Windows taskbar** is set to **Completely hidden** (marked **Recommended** in the first-run guide). You can also switch it instantly by right-clicking the bar (**Hide / Show Windows taskbar**) or under **Settings > General > Windows taskbar**.
- **Emergency restore:** Press **Ctrl + Alt + Shift + R** at any time to bring back the Windows taskbar.
- **In-app updates:** The updater points to this fork (`Cerbie77/Lucent-Obsidian/releases/latest/download/latest.json`) so updates will never overwrite your fork with upstream. Fork releases sign automatically and publish `latest.json` when you set the `TAURI_SIGNING_PRIVATE_KEY` secret and `LUCENT_UPDATE_PUBKEY` repository variable. Downloads are verified over HTTPS against a SHA-256 hash and a minisign signature.
- **Local data & privacy:** No telemetry. Settings, pins, and widget data stay in `%APPDATA%\lucent-obsidian`. Taskbar state, appbars, and `exit.log` share `%APPDATA%\lucent` so Lucent and Lucent Obsidian stay aligned on the original Windows taskbar.
- **Network usage (all already built; each only goes online when enabled or used):**
  - **Website Start tiles** fetch icons directly from the site itself (public HTTP/HTTPS targets only, never a third-party favicon service) and cache a copy locally.
  - **Lyrics** (off by default) send artist, title, album, and track length to free lyrics services ([LRCLIB](https://lrclib.net), LyricsPlus, Unison, then Binimum, lrcmux, Kugou, and NetEase when needed).
  - **Lucent Stage** goes online only while open (wallpaper mode is off by default). It queries YouTube for the video, lyrics services, Deezer's public catalogue, Google Fonts, and [SponsorBlock](https://sponsor.ajay.app) (hash prefix only). Upcoming queue data is read from local Deezer/Kernl/Liner state or Spotify/YouTube Music when playing.
  - **Dictation** (off by default) opens the microphone only while recording and sends audio only to the endpoint you configure.
  - **Trending** queries Google Trends for your country only while the widget is on a bar.
  - **Currency rates** query [Frankfurter](https://api.frankfurter.dev) only when exchange rates are used.
  - **AI Chat & AI Usage** connect only to the providers or accounts you configure (DeepSeek, Gemini, OpenRouter, MiniMax, Cursor Team Admin, Kimi/Moonshot, Claude/Codex/Gemini CLI/Antigravity, Ollama, LM Studio, or Bionic/OpenAI).
  - **API widgets & Calendar feeds** query only the URLs or `.ics` feeds you configure.
- **Languages:** 17 languages supported, with right-to-left layout for Arabic, Persian, and Hebrew.

## Verify the Download

Each release's notes provide the SHA-256 hash of the installer:

```powershell
Get-FileHash .\LucentObsidian_*_x64-setup.exe -Algorithm SHA256
```

## Build from Source

Requirements: Windows 10 or 11 x64, Rust stable (MSVC), and NSIS 3 for the installer.

```powershell
cargo test --workspace --exclude glyphon -- --skip control_panel_is_in_the_index
cargo run --release -p lucent-app
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

Build output goes to `C:\BuildCache\lucent-optimized` (see `.cargo/config.toml`).

## Antivirus Transparency

Unsigned Windows installers are occasionally flagged by heuristics. These are the sensitive Win32 APIs the app uses and why:

| API | Why |
|---|---|
| DXGI desktop duplication, `WDA_EXCLUDEFROMCAPTURE` | Live glass refracts what is behind the bar. Frames stay in memory and are never saved or sent. |
| `SetWinEventHook` | Detects foreground changes to hide the bar in front of fullscreen games and apps, and watches `EVENT_OBJECT_SHOW` to re-hide/cloak Explorer's taskbar instantly when `Completely Hidden` is active. |
| `SetLayeredWindowAttributes` (`WS_EX_LAYERED`) | Applies an invisible, click-through alpha-0 cloak to Explorer's taskbar while `Completely Hidden` is active (preventing 1-frame flashes); cleanly restored on exit, mode switch, `Ctrl + Alt + Shift + R`, or crash repair. |
| `SetWindowsHookEx` (mouse, keyboard) | Drives the minimize animation, Windows key handling, and Alt+Tab. Keys are never recorded. |
| `SendInput` | Pastes clipboard items and sends media or Windows keys. |
| `AddClipboardFormatListener` | Powers clipboard history. Copies marked private by password managers are ignored. |

The app never reads or writes another program's memory and injects no code.

## Upstream, Contributors & Credits

Special thanks to **[Ayoub-Yone](https://github.com/Ayoub-Yone)**, the original creator of Lucent Obsidian.

Upstream project links: [Ayoub-Yone/Lucent-Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) · [Discord](https://discord.gg/y2U57CQ5CC) · [Ko-fi (Ayoub-Yone)](https://ko-fi.com/ayoubyone)

Fork support: [Cerbie77/Lucent-Obsidian](https://github.com/Cerbie77/Lucent-Obsidian) · [Buy Me a Coffee (Cerbie77)](https://buymeacoffee.com/cerbie77)

Code in Lucent Obsidian came from these contributors:

[Ayoub-Yone](https://github.com/Ayoub-Yone) · [levox00](https://github.com/levox00) · [Torfiy](https://github.com/Torfiy) · [74benet](https://github.com/74benet) · [xzcrpw](https://github.com/xzcrpw) · [Rutra09](https://github.com/Rutra09) · [gomeslxy](https://github.com/gomeslxy) · [QJChen-CN](https://github.com/QJChen-CN) · [enwying](https://github.com/enwying) · [Jr](https://github.com/g8x0) · [xiumao0](https://github.com/xiumao0) · [Melvyn John Paleguin](https://github.com/MelvynPals) · [TK.Abyss](https://github.com/TokyoTF)

Thanks to **[Ayoub-Yone](https://github.com/Ayoub-Yone)** and everyone who reported bugs and tested fixes upstream:

[antocaffa](https://github.com/antocaffa) · [Danat3](https://github.com/Danat3) · [danielc1304](https://github.com/danielc1304) · [DejaVuDarren](https://github.com/DejaVuDarren) · [dxrksin](https://github.com/dxrksin) · [F1nty-tech](https://github.com/F1nty-tech) · [gethetheh](https://github.com/gethetheh) · [IMMENSE-BUILDER](https://github.com/IMMENSE-BUILDER) · [Itsdawid14](https://github.com/Itsdawid14) · [knmaomao](https://github.com/knmaomao) · [Mete682](https://github.com/Mete682) · [mitoisgrowing](https://github.com/mitoisgrowing) · [ppholl](https://github.com/ppholl) · [SifouByte](https://github.com/SifouByte) · [tideter](https://github.com/tideter) · [TotallyNotSeif](https://github.com/TotallyNotSeif) · [worldwide22](https://github.com/worldwide22) · [xoteqh](https://github.com/xoteqh) · [zoyadzaka](https://github.com/zoyadzaka)

## License

[MIT](LICENSE). See [CREDITS.md](CREDITS.md).
