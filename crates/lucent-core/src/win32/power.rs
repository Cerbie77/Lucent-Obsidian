//! Windows-button power section: lock, sleep, restart, shut down. Restart and shut down are only
//! sent after the in-menu confirmation step. `LUCENT_POWER_DRY_RUN=1` logs the action to
//! exit.log instead of running it (end-to-end checks never power the machine off).

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// Tracks a pending scheduled shutdown/restart timer: `(is_restart, deadline, warned_mask)`.
/// `warned_mask`: bit 0 = 5-minute warning emitted, bit 1 = 1-minute warning emitted.
static SCHEDULED: Mutex<Option<(bool, Instant, u8)>> = Mutex::new(None);
/// Tracks a pending scheduled sleep timer deadline.
static SLEEP_AT: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Lock,
    Sleep,
    /// Schedule sleep after `minutes`.
    SleepIn(u32),
    Restart,
    Shutdown,
    /// Schedule a shutdown after `minutes` (`shutdown.exe /s /t <secs>`).
    ShutdownIn(u32),
    /// Schedule a restart after `minutes` (`shutdown.exe /r /t <secs>`).
    RestartIn(u32),
    /// Cancel a pending scheduled shutdown, restart, or sleep timer.
    CancelShutdown,
}

impl PowerAction {
    pub fn parse(raw: &str) -> Option<PowerAction> {
        match raw {
            "lock" => Some(PowerAction::Lock),
            "sleep" => Some(PowerAction::Sleep),
            "restart" => Some(PowerAction::Restart),
            "shutdown" => Some(PowerAction::Shutdown),
            "shutdown-15" => Some(PowerAction::ShutdownIn(15)),
            "shutdown-30" => Some(PowerAction::ShutdownIn(30)),
            "shutdown-60" => Some(PowerAction::ShutdownIn(60)),
            "sleep-15" => Some(PowerAction::SleepIn(15)),
            "sleep-30" => Some(PowerAction::SleepIn(30)),
            "sleep-60" => Some(PowerAction::SleepIn(60)),
            "restart-15" => Some(PowerAction::RestartIn(15)),
            "restart-30" => Some(PowerAction::RestartIn(30)),
            "restart-60" => Some(PowerAction::RestartIn(60)),
            "shutdown-cancel" => Some(PowerAction::CancelShutdown),
            _ => None,
        }
    }

    /// `shutdown.exe` arguments (restart / shut down / timer only). The normal session-end path runs, so
    /// WM_QUERYENDSESSION restores the taskbar before Windows goes down.
    fn shutdown_args(self) -> Option<Vec<String>> {
        match self {
            PowerAction::Restart => Some(vec!["/r".into(), "/t".into(), "0".into()]),
            PowerAction::Shutdown => Some(vec!["/s".into(), "/t".into(), "0".into()]),
            PowerAction::ShutdownIn(mins) => Some(vec!["/s".into(), "/t".into(), mins.saturating_mul(60).to_string()]),
            PowerAction::RestartIn(mins) => Some(vec!["/r".into(), "/t".into(), mins.saturating_mul(60).to_string()]),
            PowerAction::CancelShutdown => Some(vec!["/a".into()]),
            PowerAction::Lock | PowerAction::Sleep | PowerAction::SleepIn(_) => None,
        }
    }
}

/// Returns `(is_restart, seconds_remaining)` when a scheduled power timer is active.
pub fn scheduled() -> Option<(bool, u64)> {
    let mut guard = SCHEDULED.lock();
    let (is_restart, deadline, _) = (*guard)?;
    let now = Instant::now();
    if deadline <= now {
        *guard = None;
        return None;
    }
    Some((is_restart, deadline.duration_since(now).as_secs()))
}

/// Fires once when an active timer enters the 5-minute (`<= 300s`) or 1-minute (`<= 60s`) window.
pub fn poll_warning() -> Option<(bool, u64)> {
    let mut guard = SCHEDULED.lock();
    let (is_restart, deadline, mask) = (*guard).as_mut()?;
    let now = Instant::now();
    if *deadline <= now {
        *guard = None;
        return None;
    }
    let secs = deadline.duration_since(now).as_secs();
    if secs <= 60 && (*mask & 2) == 0 {
        *mask |= 3;
        return Some((*is_restart, secs));
    }
    if secs <= 300 && (*mask & 1) == 0 {
        *mask |= 1;
        return Some((*is_restart, secs));
    }
    None
}

/// Returns true once when a scheduled `SleepIn` deadline has been reached.
pub fn poll_sleep() -> bool {
    let mut guard = SLEEP_AT.lock();
    let Some(deadline) = *guard else { return false };
    if Instant::now() >= deadline {
        *guard = None;
        return true;
    }
    false
}

fn note_scheduled(action: PowerAction) {
    let mut guard = SCHEDULED.lock();
    match action {
        PowerAction::ShutdownIn(mins) => {
            *guard = Some((false, Instant::now() + Duration::from_secs(u64::from(mins).saturating_mul(60)), 0));
        }
        PowerAction::RestartIn(mins) => {
            *guard = Some((true, Instant::now() + Duration::from_secs(u64::from(mins).saturating_mul(60)), 0));
        }
        PowerAction::SleepIn(mins) => {
            *SLEEP_AT.lock() = Some(Instant::now() + Duration::from_secs(u64::from(mins).saturating_mul(60)));
        }
        PowerAction::CancelShutdown | PowerAction::Shutdown | PowerAction::Restart => {
            *guard = None;
            *SLEEP_AT.lock() = None;
        }
        PowerAction::Lock | PowerAction::Sleep => {}
    }
}

fn dry_run() -> bool {
    std::env::var("LUCENT_POWER_DRY_RUN").is_ok_and(|v| v == "1")
}

pub fn run(action: PowerAction) -> Result<(), String> {
    if dry_run() {
        note_scheduled(action);
        super::exit_log(&format!("power action (dry run): {action:?}"));
        return Ok(());
    }
    if let Some(args) = action.shutdown_args() {
        let res = Command::new("shutdown.exe")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("shutdown.exe: {e}"));
        if res.is_ok() {
            note_scheduled(action);
        }
        return res;
    }
    unsafe {
        match action {
            PowerAction::Lock => LockWorkStation().map_err(|e| e.to_string()),
            PowerAction::SleepIn(_) => {
                note_scheduled(action);
                Ok(())
            }
            // Sleep (not hibernate), wake events allowed.
            _ => {
                if SetSuspendState(false, false, false) {
                    Ok(())
                } else {
                    Err("SetSuspendState failed".into())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PowerAction, parse_active_guid, valid_guid};

    #[test]
    fn only_known_actions_parse_and_only_restart_shutdown_use_shutdown_exe() {
        assert_eq!(PowerAction::parse("lock"), Some(PowerAction::Lock));
        assert_eq!(PowerAction::parse("sleep"), Some(PowerAction::Sleep));
        assert_eq!(PowerAction::parse("hibernate"), None);
        assert_eq!(PowerAction::parse("Shutdown"), None);
        assert_eq!(PowerAction::Restart.shutdown_args(), Some(vec!["/r".into(), "/t".into(), "0".into()]));
        assert_eq!(PowerAction::Shutdown.shutdown_args(), Some(vec!["/s".into(), "/t".into(), "0".into()]));
        assert_eq!(PowerAction::parse("shutdown-30"), Some(PowerAction::ShutdownIn(30)));
        assert_eq!(PowerAction::ShutdownIn(15).shutdown_args(), Some(vec!["/s".into(), "/t".into(), "900".into()]));
        assert_eq!(PowerAction::parse("restart-30"), Some(PowerAction::RestartIn(30)));
        assert_eq!(PowerAction::RestartIn(60).shutdown_args(), Some(vec!["/r".into(), "/t".into(), "3600".into()]));
        assert_eq!(PowerAction::CancelShutdown.shutdown_args(), Some(vec!["/a".into()]));
        assert_eq!(PowerAction::Lock.shutdown_args(), None);
        assert_eq!(PowerAction::Sleep.shutdown_args(), None);
    }

    #[test]
    fn power_plan_guid_helpers() {
        assert!(valid_guid("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"));
        assert!(!valid_guid("8c5e7fda; calc.exe"));
        assert!(!valid_guid(""));
        assert_eq!(
            parse_active_guid("Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)"),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e".into())
        );
    }
}

/// Validates a canonical Windows power scheme GUID (`8-4-4-4-12` hex). Pure.
pub fn valid_guid(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    b.iter().enumerate().all(|(i, &c)| match i {
        8 | 13 | 18 | 23 => c == b'-',
        _ => c.is_ascii_hexdigit(),
    })
}

/// Extracts the active power scheme GUID from `powercfg /getactivescheme` output. Pure.
pub fn parse_active_guid(out: &str) -> Option<String> {
    out.split_whitespace().find(|tok| valid_guid(tok)).map(|s| s.to_ascii_lowercase())
}

/// Reads the currently active Windows power scheme GUID.
pub fn active_power_plan() -> Option<String> {
    let out = Command::new("powercfg").arg("/getactivescheme").creation_flags(CREATE_NO_WINDOW.0).output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_active_guid(&String::from_utf8_lossy(&out.stdout))
}

/// Resolves a Game Mode preset (`"high"` | `"balanced"` | `"ultimate"`) to an installed scheme GUID.
pub fn resolve_power_plan(preset: &str) -> Option<String> {
    const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
    const HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
    const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
    match preset {
        "balanced" => Some(BALANCED.into()),
        "high" => Some(HIGH.into()),
        "ultimate" => {
            let list = Command::new("powercfg").arg("/list").creation_flags(CREATE_NO_WINDOW.0).output().ok();
            let text = list.map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase()).unwrap_or_default();
            if text.contains(ULTIMATE) {
                Some(ULTIMATE.into())
            } else {
                Some(HIGH.into())
            }
        }
        _ => None,
    }
}

/// Switches the active Windows power scheme to a validated GUID.
pub fn set_power_plan(guid: &str) -> Result<(), String> {
    if !valid_guid(guid) {
        return Err("invalid power plan GUID".into());
    }
    let ok = Command::new("powercfg").args(["/setactive", guid]).creation_flags(CREATE_NO_WINDOW.0).status().map_err(|e| e.to_string())?.success();
    if ok { Ok(()) } else { Err(format!("powercfg /setactive {guid}")) }
}

/// The PC actually has a battery (a laptop, tablet or handheld). A desktop reports "no system battery" on mains
/// power, and its tile would only ever read "Plugged in": the widget stays out of the bar and the picker.
pub fn has_battery() -> bool {
    // BATTERY_FLAG_NO_BATTERY: the one flag of SYSTEM_POWER_STATUS::BatteryFlag a desktop reports.
    const NO_BATTERY: u8 = 128;
    let mut status = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
    unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut status) }.is_ok() && status.BatteryFlag != NO_BATTERY
}

/// Windows' battery saver (Energy saver) is on right now.
pub fn battery_saver() -> bool {
    let mut status = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
    unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut status) }.is_ok() && status.SystemStatusFlag == 1
}

/// Turns battery saver on or off through its threshold: 100 % starts it at once (on battery), 20 % is Windows' default.
// shortcut: no public API toggles it directly; on mains power Windows only applies it once the PC runs on battery.
pub fn set_battery_saver(on: bool) -> Result<(), String> {
    let level = if on { "100" } else { "20" };
    for args in [&["/setdcvalueindex", "SCHEME_CURRENT", "SUB_ENERGYSAVER", "ESBATTTHRESHOLD", level][..], &["/setactive", "SCHEME_CURRENT"][..]] {
        let ok = Command::new("powercfg").args(args).creation_flags(CREATE_NO_WINDOW.0).status().map_err(|e| e.to_string())?.success();
        if !ok {
            return Err(format!("powercfg {}", args.join(" ")));
        }
    }
    Ok(())
}
