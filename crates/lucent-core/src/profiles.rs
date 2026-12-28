//! Context-aware Profile & Automation Rules engine.
//! Matches rules by power source (AC/battery), monitor count/width, foreground exe, and time-of-day window.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileContext {
    pub on_battery: bool,
    pub monitor_count: u32,
    pub primary_width: u32,
    /// Lowercased foreground executable file name (e.g. `code.exe`).
    pub foreground_exe: String,
    /// Current minute of the day (`0..1440`).
    pub minute_of_day: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRule {
    pub name: String,
    pub enabled: bool,
    /// Preset name or theme override to apply when matched.
    pub preset_name: Option<String>,
    /// Optional power condition: `"ac"` | `"battery"`.
    pub power: Option<String>,
    /// Optional minimum monitor count.
    pub min_monitors: Option<u32>,
    /// Optional minimum primary monitor width (px).
    pub min_width: Option<u32>,
    /// Optional foreground exe match (case-insensitive).
    pub app_exe: Option<String>,
    /// Optional start/end minute of day (`0..1440`), supports wrapping past midnight.
    pub start_minute: Option<u16>,
    pub end_minute: Option<u16>,
    /// Optional Windows power plan preset (`"balanced"` | `"high"` | `"ultimate"`).
    pub power_plan: Option<String>,
}

/// Checks whether `minute` lies inside `[start, end)`, wrapping cleanly past midnight. Pure.
pub fn in_time_window(minute: u16, start: u16, end: u16) -> bool {
    if start == end {
        return true;
    }
    if start < end {
        minute >= start && minute < end
    } else {
        minute >= start || minute < end
    }
}

/// Returns true when every configured condition on `rule` matches `ctx`. Pure.
pub fn matches_rule(rule: &ProfileRule, ctx: &ProfileContext) -> bool {
    if !rule.enabled {
        return false;
    }
    if let Some(p) = &rule.power {
        match p.as_str() {
            "battery" if !ctx.on_battery => return false,
            "ac" if ctx.on_battery => return false,
            _ => {}
        }
    }
    if let Some(min_m) = rule.min_monitors {
        if ctx.monitor_count < min_m {
            return false;
        }
    }
    if let Some(min_w) = rule.min_width {
        if ctx.primary_width < min_w {
            return false;
        }
    }
    if let Some(exe) = &rule.app_exe {
        let want = exe.trim().to_ascii_lowercase();
        if !want.is_empty() && ctx.foreground_exe.to_ascii_lowercase() != want {
            return false;
        }
    }
    if let (Some(start), Some(end)) = (rule.start_minute, rule.end_minute) {
        if !in_time_window(ctx.minute_of_day, start, end) {
            return false;
        }
    }
    true
}

/// Picks the first enabled matching profile rule. Pure.
pub fn select_profile<'a>(rules: &'a [ProfileRule], ctx: &ProfileContext) -> Option<&'a ProfileRule> {
    rules.iter().find(|r| matches_rule(r, ctx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_rules_match_power_monitors_app_and_midnight_wrap() {
        let rules = vec![
            ProfileRule {
                name: "Night Desk".into(),
                enabled: true,
                preset_name: Some("Night".into()),
                power: Some("ac".into()),
                min_monitors: Some(2),
                min_width: Some(3440),
                app_exe: None,
                start_minute: Some(22 * 60),
                end_minute: Some(6 * 60),
                power_plan: None,
            },
            ProfileRule {
                name: "Battery Travel".into(),
                enabled: true,
                preset_name: Some("Eco".into()),
                power: Some("battery".into()),
                ..ProfileRule::default()
            },
        ];
        let desk = ProfileContext { on_battery: false, monitor_count: 2, primary_width: 3440, foreground_exe: "code.exe".into(), minute_of_day: 23 * 60 };
        assert_eq!(select_profile(&rules, &desk).map(|r| r.name.as_str()), Some("Night Desk"));
        let laptop = ProfileContext { on_battery: true, monitor_count: 1, primary_width: 1920, foreground_exe: "edge.exe".into(), minute_of_day: 12 * 60 };
        assert_eq!(select_profile(&rules, &laptop).map(|r| r.name.as_str()), Some("Battery Travel"));
        assert!(in_time_window(60, 22 * 60, 6 * 60));
        assert!(!in_time_window(12 * 60, 22 * 60, 6 * 60));
    }
}
