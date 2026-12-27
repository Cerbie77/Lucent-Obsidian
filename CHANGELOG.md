# Changelog

Changes applied in this fork on top of upstream **Lucent Obsidian v3.0.30** (`d78f438`).

## [3.0.32] - 2026-12-27 (`b55180e`, `1004dc3`, `570a0fe`, `5219616`, `f9d17b5`, `dcabbef`, `fa07a25`, `f32368f`, `79c3af1`, `bbbaa5e`)

### Features
- **Divider widget (`crates/lucent-app/src/widgets/utility.rs`, `crates/lucent-app/src/widgets/mod.rs`, `crates/lucent-app/src/picker.rs`)** *(upstream #284)*: Added a `divider` widget (`Span::Auto`, 14 px wide hairline rule, vertical on top/bottom bars, horizontal on side bars), registered under Utilities in the picker.
- **Spacer widget (`crates/lucent-app/src/widgets/utility.rs`, `crates/lucent-app/src/widgets/mod.rs`, `crates/lucent-app/src/picker.rs`)**: Added a `spacer` widget (`1x1`, `2x1`, `3x1`) under Utilities to push icon and widget groups apart on the bar.
- **Custom Command widget (`crates/lucent-app/src/widgets/command.rs`, `crates/lucent-app/src/widgets/mod.rs`, `crates/lucent-app/src/picker.rs`)**: Added a `command` widget (`1x1`, `2x1`, `3x1`, `CATALOG` count now `71`) under Developer that runs a user-configured PowerShell command on a configurable interval (5 s to 5 min) with `CREATE_NO_WINDOW`, a 5 s timeout, and a 16 KB stdout cap, parsing JSON `{ label, value, color, progress }` or the first non-empty line (with unit tests).
- **Window snap menu (`crates/lucent-core/src/win32/apps_enum.rs`, `crates/lucent-app/src/ui/menu.rs`, `crates/lucent-app/src/dock.rs`, `crates/lucent-app/src/main.rs`)**: Added **Snap left**, **Snap right**, **Maximize**, and **Center** actions to running app context menus using `snap_window()` against the monitor work area.
- **More prominent Windows taskbar hiding (`crates/lucent-app/src/wizard.rs`, `crates/lucent-app/src/settings.rs`, `crates/lucent-app/src/ui/menu.rs`, `crates/lucent-app/src/dock.rs`)**: Added a **Recommended** badge and restore-shortcut reminder on the **Windows taskbar** choice in the first-run guide, moved **Windows taskbar** mode to the top of its Settings section with an explicit hint, and added a one-click **Hide / Show Windows taskbar** toggle (`Action::ToggleTaskbar`) to the bar's right-click menu.
- **Search palette power timers (`crates/lucent-app/src/widgets/say.rs`)**: Added natural-language timer commands (`shutdown in 30 min`, `restart in 15`, `cancel timer`) in English and French with confirmation before scheduling (with unit tests).
- **Scheduled shutdown & restart timers with live countdown (`crates/lucent-core/src/win32/power.rs`, `crates/lucent-app/src/ui/menu.rs`, `crates/lucent-app/src/dock.rs`, `crates/lucent-app/src/main.rs`)** *(extends upstream #289)*: Added `PowerAction::ShutdownIn(u32)` (`shutdown.exe /s /t <secs>`), `PowerAction::RestartIn(u32)` (`shutdown.exe /r /t <secs>`), and `PowerAction::CancelShutdown` (`shutdown.exe /a`), tracked active timer deadlines via `power::scheduled()`, emitted 5-minute and 1-minute toast warnings via `power::poll_warning()`, and exposed **Shut down / Restart in 15 min, 30 min, or 1 hr** plus **Cancel timer** with a live remaining countdown in the Power menu (with unit tests).
- **Bluetooth battery percentage (`crates/lucent-app/src/widgets/system.rs`)** *(upstream #302)*: Displayed color-coded battery percentages (reusing `devices::ring_color`) for connected Bluetooth devices in `radio_list()` when Windows reports a level.
- **Wi-Fi signal percentage (`crates/lucent-app/src/widgets/system.rs`)**: Displayed color-coded signal quality percentages for available Wi-Fi networks in `radio_list()`.
- **Opt-in browser profile separation (`crates/lucent-core/src/storage/settings.rs`, `crates/lucent-core/src/win32/apps_enum.rs`, `crates/lucent-app/src/settings.rs`, `crates/lucent-app/src/main.rs`)** *(upstream #286)*: Added `separate_browser_profiles` (default `false`, preserving existing pin-matching behavior) with a **Separate browser profiles** toggle in Settings to split Chromium profile AUMIDs (e.g. `Chrome.Profile2`, `MSEdge.UserData.Profile1`) into distinct taskbar entries.
- **Diagnostics Markdown summary & inline log tail (`crates/lucent-core/src/diagnostics.rs`, `crates/lucent-app/src/settings.rs`)**: Added `markdown_summary()` producing a sanitized Markdown snapshot (version, uptime, GPU, monitor count, recent errors) wired to a **Copy summary** button in **Settings > About > Diagnostics**, plus an inline view of the last 5 sanitized lines of `exit.log` (with unit tests).
- **Calendar Join meeting button (`crates/lucent-app/src/widgets/calendar.rs`)**: Added `is_meeting_url()` detecting Zoom, Teams, Google Meet, Webex, Whereby, Jitsi, and GoToMeeting links and rendered a one-click **Join** pill button on matching agenda rows (with unit tests).
- **Clipboard URL quick-open, copy & live search (`crates/lucent-app/src/widgets/clipboard.rs`)**: Added `web_url()` detection for single-line `http://` / `https://` clipboard entries with a hover **Open** button (`glyph::OPEN`), a hover **Copy** button (`glyph::COPY`) to copy text without pasting immediately, and a live search box inside the Clipboard flyout (Escape clears the query first, then closes the flyout).
- **Free Storage per-drive picker (`crates/lucent-app/src/widgets/system.rs`)**: Added a `drive` widget option letting users pick any detected fixed drive (`System`, `C:`, `D:`, ...) from `telemetry::details` while showing the drive letter on the tile and highlighting low space (`< 10%` free) in red.
- **Pomodoro auto Do Not Disturb (`crates/lucent-app/src/widgets/utility.rs`)**: Automatically enables Do Not Disturb when starting a focus round (only if it was not already enabled) and restores it off when the focus round pauses, resets, or completes.

### Performance
- **UI shader (`crates/lucent-render/src/ui.wgsl`)** *(ref upstream #291)*: Compute `dpdx`/`dpdy` once in uniform control flow and branch with `textureSampleGrad` so untextured solid, gradient, and shadow quads perform **0 texture fetches** instead of 3 wasted samples per pixel, and textured quads sample only the single texture they use.
- **Glass composite shader (`crates/lucent-render/src/glass.wgsl`)** *(ref upstream #291)*: Early-return `0.0` in `dropletPx` when `u_hoverActive() <= 0.0001` (skipping `tanh` and two `exp` calls per pixel while idle). Skip RGB prism dispersion samples on the flat interior (`bevel2 <= 0.0`) and skip `clearTex` when `sharpMix <= 0.001`.
- **Shared HTTP clients (`crates/lucent-core/src/providers/`)**: Cache shared `once_cell::sync::Lazy<reqwest::Client>` instances instead of recreating TLS contexts and connection pools per request (`lyrics::client()` is reused by `lyrics`, `clip`, `mood`, `queue`, `rates`, and `trends`; `chat.rs` and `site_icon.rs` cache their own clients).
- **Stage action worker (`crates/lucent-app/src/stage.rs`)**: Reuse a single `lucent-stage-act` worker thread for fast commands (play/pause, seek, 50 ms volume drags) instead of spawning a new OS thread on every event.
- **Lossless PNG asset optimization (`crates/lucent-app/assets/`)**: Recompressed 42 embedded PNGs losslessly (`optimize=True`, `compress_level=9`), verified pixel-identical RGBA equality, saving 88 KB in embedded assets.

### Bug Fixes
- **Left/right edge offset (`crates/lucent-app/src/overlay.rs`)** *(upstream #303)*: Applied `offset` and `pad` clamping in `bar_rect()` for `"left"` and `"right"` positions, matching `window_rect()`.
- **Game mode on secondary monitors (`crates/lucent-app/src/watch.rs`)** *(upstream #282)*: Required `f.game && f.monitor == d.monitor` when `keep_others` is enabled so another monitor's bar does not flash off during `GAME_LEAVE_GRACE` when focus moves to a non-game window.
- **Start menu action bar click-through (`crates/lucent-app/src/widgets/start.rs`)** *(upstream #290)*: Consumed `ui.input.release` and `ui.input.press_at` when clicking `pin_bar` actions/close/color swatches, `folder_bar` actions/close, `radio_tile` chevron/right-click, and `switch_tile` remove badges so clicks do not fall through to launch the app underneath.
- **Lucent Stage WebView & JS (`crates/lucent-app/src/stage.rs`, `crates/lucent-app/src/stage/index.html`)**:
  - Disabled browser accelerator keys via `ICoreWebView2Settings3::SetAreBrowserAcceleratorKeysEnabled(false)` (blocks `F5`, `Ctrl+P`, `Ctrl+S`, `Ctrl+F`).
  - Guarded `formatToParts` lookups in `clock()` with safe fallbacks.
  - Paused the 1 s `clock()` and 400 ms video sync intervals while `idle === true` (and refreshed the clock when waking).
  - Null-checked `e.newValue` in the `storage` listener for `clock:size`.
  - Coalesced `resize` updates with `requestAnimationFrame`.
  - Escaped CSS `url(...)` values via `cssUrl()`.
  - Matched both `title` and `artist` in `ahead()` before falling back to `title` only.
  - Guarded missing `c.sync` in `videoTime()`.
  - Exempted `#seek` from global `ArrowLeft`/`ArrowRight` ±5 s handling so keyboard arrow presses don't double-seek.
- **Google Trends RSS parsing (`crates/lucent-core/src/providers/trends.rs`)**: Unwrapped `<![CDATA[...]]>` and decoded numeric XML entities (`&#...;` / `&#x...;`) without breaking unbound `<ht:*>` prefixes; sliced the UTF-16 registry buffer to `size / 2` in `country()`.
- **NSIS `/WIPEDATA` uninstall check (`packaging/nsis/installer.nsi`)**: Added `un.HasMsiLucent` to check `HKLM` for the machine-wide MSI edition of Lucent (in addition to `HKCU`) before removing `%APPDATA%\lucent`.
- **Diagnostics summary cache key (`crates/lucent-app/src/diag.rs`)**: Included `capture_visible` in the 2 s cache key so toggling screenshot visibility updates the Diagnostics row immediately.
- **Rust 2024 binding mode (`crates/lucent-core/src/win32/power.rs`)**: Removed redundant `ref mut` inside implicitly-borrowing `as_mut()` pattern in `poll_warning()`.

### Security & Reliability
- **Updater (`crates/lucent-app/src/update.rs`, `crates/lucent-core/src/updater.rs`)**:
  - Added a `BusyGuard` `Drop` guard so `BUSY` cannot remain permanently stuck after a panic.
  - Enforced a 256 MiB download cap inside the `chunk()` loop (not just `with_capacity`).
  - Required `https://` for remote update URLs unless `LUCENT_UPDATE_FEED` is explicitly set for dry runs.
  - Updated `key()` to compare numeric SemVer pre-release identifiers numerically (`alpha.2` < `alpha.10`) with a unit test.
  - Pointed `FEED` to `Cerbie77/Lucent-Obsidian/releases/latest/download/latest.json`, added compile-time `LUCENT_UPDATE_PUBKEY` override (using `if k.is_empty()` for stable `const` evaluation), saved a copy of each verified installer to `%LOCALAPPDATA%\lucent-obsidian\updates\previous-setup.exe` for rollback (`previous_installer()`), updated `scripts/build-release.ps1` with `-Repo` and `npx --yes @tauri-apps/cli`, and wired optional `-Sign` signing into `.github/workflows/release.yml`.
- **SQLite startup & recovery (`crates/lucent-core/src/storage/db.rs`)**: Switched startup check from `PRAGMA integrity_check` to `PRAGMA quick_check`, triggered `rebuild()` only on actual corruption (`DatabaseCorrupt` / `NotADatabase` or non-`"ok"` output) instead of transient errors like `SQLITE_BUSY`, and removed stale `.db.rebuild-wal` / `-shm` files before rebuilding.
- **Site icon fetcher (`crates/lucent-core/src/providers/site_icon.rs`)**: Added `is_public_url()` and a custom redirect policy blocking non-HTTP(S) schemes, `localhost`, loopback, private, link-local, unspecified, and IPv4-mapped IPv6 literals (with unit tests). Used unique per-fetch `.part` temp filenames and cleaned them up on rename failure.
- **API poller bounds (`crates/lucent-core/src/providers/api_poller.rs`)**: Added a 10 s `connect_timeout` on `CLIENT` and capped `send_json()` reads at 8 MiB.

### Build Hygiene
- **Release script (`scripts/build-release.ps1`)**: Preferred a globally installed `tauri` CLI when `-Sign` is passed, falling back to `npx --no-install tauri signer sign`.
- **Automated GitHub Release workflow (`.github/workflows/release.yml`)**: Builds, tests, computes SHA-256 notes, and publishes the NSIS installer automatically on `v*` tag pushes or manual dispatch.
- **Informational Clippy check (`.github/workflows/build.yml`)**: Runs `cargo clippy --workspace --exclude glyphon --all-targets` (`continue-on-error: true`) in CI to surface lints without blocking builds.
