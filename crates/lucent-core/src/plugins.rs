//! Scriptable local widget Plugin SDK (`%APPDATA%\lucent-obsidian\plugins\<id>\manifest.json`).
//! Validates plugin IDs, runner types, intervals, and HTTPS click URLs without executing anything on load.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_runner")]
    pub runner: String,
    pub command: String,
    #[serde(default = "default_interval")]
    pub interval_secs: u64,
    #[serde(default)]
    pub click_url: Option<String>,
    #[serde(default)]
    pub sparkline: bool,
}

fn default_runner() -> String {
    "powershell".into()
}

fn default_interval() -> u64 {
    30
}

/// Strict plugin id validation: ASCII alphanumeric, `-`, `_`, 1..=48 chars (prevents path traversal). Pure.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && !id.starts_with(['-', '.'])
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Validates a parsed plugin manifest. Pure.
pub fn validate(m: &PluginManifest) -> Result<(), String> {
    if !valid_id(&m.id) {
        return Err("invalid plugin id (use letters, digits, - or _)".into());
    }
    if m.name.trim().is_empty() || m.name.chars().count() > 64 {
        return Err("invalid plugin name".into());
    }
    if !matches!(m.runner.as_str(), "powershell" | "python" | "exe") {
        return Err("runner must be powershell, python, or exe".into());
    }
    if m.command.trim().is_empty() || m.command.len() > 2048 {
        return Err("invalid plugin command".into());
    }
    if !(5..=3600).contains(&m.interval_secs) {
        return Err("intervalSecs must be between 5 and 3600".into());
    }
    if let Some(url) = &m.click_url {
        let ok = reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some());
        if !ok {
            return Err("clickUrl must use https://".into());
        }
    }
    Ok(())
}

/// Default plugins directory: `%APPDATA%\lucent-obsidian\plugins`.
pub fn plugins_dir() -> PathBuf {
    crate::storage::db::data_dir().join("plugins")
}

/// Creates the plugins directory and writes a reference `_example` manifest if absent.
pub fn ensure_plugins_dir() -> std::io::Result<PathBuf> {
    let dir = plugins_dir();
    std::fs::create_dir_all(&dir)?;
    let sample_dir = dir.join("example-uptime");
    let sample_file = sample_dir.join("manifest.json");
    if !sample_file.exists() {
        let _ = std::fs::create_dir_all(&sample_dir);
        let _ = std::fs::write(&sample_file, sample_manifest_json());
    }
    Ok(dir)
}

/// Sample plugin manifest template. Pure.
pub fn sample_manifest_json() -> String {
    serde_json::to_string_pretty(&PluginManifest {
        id: "example-uptime".into(),
        name: "System Uptime".into(),
        description: "Shows PC uptime via PowerShell".into(),
        runner: "powershell".into(),
        command: "$u = (Get-Date) - (Get-CimInstance Win32_OperatingSystem).LastBootUpTime; @{ label = 'UP'; value = ('{0}d {1}h' -f $u.Days, $u.Hours) } | ConvertTo-Json -Compress".into(),
        interval_secs: 60,
        click_url: None,
        sparkline: false,
    })
    .unwrap_or_default()
}

/// Discovers and validates all `manifest.json` files inside `root`.
pub fn load_from(root: &Path) -> Vec<PluginManifest> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path().join("manifest.json");
        let Ok(raw) = std::fs::read_to_string(&path) else { continue };
        let Ok(manifest) = serde_json::from_str::<PluginManifest>(&raw) else { continue };
        if validate(&manifest).is_ok() {
            out.push(manifest);
        }
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    out
}

/// Parses a plugin manifest JSON string and validates it. Pure.
pub fn parse_manifest(raw: &str) -> Result<PluginManifest, String> {
    let m: PluginManifest = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    validate(&m)?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_sample_manifest_and_blocks_bad_inputs() {
        let m = parse_manifest(&sample_manifest_json()).unwrap();
        assert_eq!(m.id, "example-uptime");
        assert!(!valid_id("../escape"));
        assert!(!valid_id("bad space"));
        let mut bad = m.clone();
        bad.click_url = Some("http://insecure.example.com".into());
        assert!(validate(&bad).is_err());
        bad.click_url = Some("https://example.com".into());
        assert!(validate(&bad).is_ok());
        bad.interval_secs = 1;
        assert!(validate(&bad).is_err());
    }
}
