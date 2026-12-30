//! Opt-in local MCP (Model Context Protocol) server over loopback HTTP JSON-RPC 2.0 (#252).
//!
//! Disabled by default (`Settings::mcp_enabled = false`). Binds strictly to `127.0.0.1:<port>`,
//! never exposes DPAPI secrets or API keys, and restricts mutations to an explicit allowlist of
//! safe dock settings and actions.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::host::HostRef;
use crate::win32::{audio, brightness, media_smtc};

pub const DEFAULT_PORT: u16 = 37421;
const MAX_BODY_BYTES: usize = 64 * 1024;

static RUNNING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static ACTIVE_PORT: AtomicU16 = AtomicU16::new(0);

/// Safe allowlisted setting names an MCP client may mutate via `set_setting`.
pub const ALLOWED_SETTINGS: &[&str] = &[
    "theme",
    "position",
    "autoHideDock",
    "taskbarMode",
    "captureVisible",
    "gameMode",
    "doNotDisturb",
    "accent",
    "barTextColor",
    "spotlightSearch",
    "solidMaximized",
    "ecoMode",
];

/// Ensure the MCP server matches `(enabled, port)`: starts on `127.0.0.1:<port>` when enabled,
/// stops cleanly when disabled or when the port changes.
pub fn sync(host: &HostRef, enabled: bool, port: u16) {
    let port = if port < 1024 { DEFAULT_PORT } else { port };
    if !enabled {
        stop();
        return;
    }
    if RUNNING.load(Ordering::SeqCst) && ACTIVE_PORT.load(Ordering::SeqCst) == port {
        return;
    }
    stop();
    let host = host.clone();
    STOP.store(false, Ordering::SeqCst);
    let _ = std::thread::Builder::new().name("lucent-mcp".into()).spawn(move || serve(host, port));
}

pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

pub fn status_line() -> String {
    if RUNNING.load(Ordering::SeqCst) {
        format!("running on http://127.0.0.1:{}/mcp", ACTIVE_PORT.load(Ordering::SeqCst))
    } else {
        "stopped (off by default)".into()
    }
}

fn serve(host: HostRef, port: u16) {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) else {
        crate::win32::exit_log(&format!("lucent-mcp: failed to bind 127.0.0.1:{port}"));
        return;
    };
    let _ = listener.set_nonblocking(true);
    RUNNING.store(true, Ordering::SeqCst);
    ACTIVE_PORT.store(port, Ordering::SeqCst);

    while !STOP.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                if let Some(body) = read_http_body(&mut stream) {
                    let reply = handle_rpc(&body, |name, args| dispatch_tool(&host, name, args));
                    let (code, payload) = match reply {
                        Some(json_str) => ("200 OK", json_str),
                        None => ("204 No Content", String::new()),
                    };
                    let resp = format!(
                        "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(),
                        payload
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(_) => {
                std::thread::sleep(Duration::from_millis(150));
            }
        }
    }
    RUNNING.store(false, Ordering::SeqCst);
    ACTIVE_PORT.store(0, Ordering::SeqCst);
}

fn read_http_body(stream: &mut std::net::TcpStream) -> Option<String> {
    let mut reader = BufReader::new(stream);
    let mut content_len = 0usize;
    let mut line = String::new();
    // Request line
    if reader.read_line(&mut line).ok()? == 0 {
        return None;
    }
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    if content_len == 0 || content_len > MAX_BODY_BYTES {
        return None;
    }
    let mut buf = vec![0u8; content_len];
    reader.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

/// Pure JSON-RPC 2.0 MCP router (unit-testable without sockets).
pub fn handle_rpc(body: &str, mut call_tool: impl FnMut(&str, &Value) -> Result<Value, String>) -> Option<String> {
    let req: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => {
            return Some(
                json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } }).to_string(),
            );
        }
    };
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    if method.starts_with("notifications/") || id.is_none() {
        return None;
    }
    let id = id.unwrap();
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "lucent-obsidian", "version": env!("CARGO_PKG_VERSION") }
        })),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "get_status",
                    "description": "Read Lucent Obsidian runtime status (version, theme, taskbar mode, glass status, audio).",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "get_settings",
                    "description": "Read non-secret Lucent Obsidian settings JSON.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "set_setting",
                    "description": "Update an allowlisted Lucent Obsidian setting.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "key": { "type": "string", "enum": ALLOWED_SETTINGS },
                            "value": {}
                        },
                        "required": ["key", "value"]
                    }
                },
                {
                    "name": "run_action",
                    "description": "Trigger a safe desktop action (volume, mute, brightness, screens_off, media_toggle, media_next, media_prev).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "action": { "type": "string", "enum": ["volume", "mute", "brightness", "screens_off", "media_toggle", "media_next", "media_prev"] },
                            "value": {}
                        },
                        "required": ["action"]
                    }
                }
            ]
        })),
        "tools/call" => {
            let params = req.get("params").unwrap_or(&Value::Null);
            let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params.get("arguments").unwrap_or(&Value::Null);
            match call_tool(name, args) {
                Ok(out) => Ok(json!({
                    "content": [{ "type": "text", "text": serde_json::to_string_pretty(&out).unwrap_or_default() }],
                    "isError": false
                })),
                Err(msg) => Ok(json!({
                    "content": [{ "type": "text", "text": msg }],
                    "isError": true
                })),
            }
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    };
    let resp = match result {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
        Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
    };
    Some(resp.to_string())
}

/// Apply an allowlisted `set_setting` mutation onto a `Settings` struct (pure, unit-testable).
pub fn apply_setting(s: &mut crate::storage::settings::Settings, key: &str, value: &Value) -> Result<(), String> {
    if !ALLOWED_SETTINGS.contains(&key) {
        return Err(format!("setting '{key}' is not allowlisted for MCP"));
    }
    match key {
        "theme" => s.theme = value.as_str().ok_or("theme must be a string")?.to_string(),
        "position" => {
            let p = value.as_str().ok_or("position must be a string")?;
            if !matches!(p, "bottom" | "top" | "left" | "right") {
                return Err("position must be bottom, top, left, or right".into());
            }
            s.position = p.to_string();
        }
        "autoHideDock" => s.auto_hide_dock = value.as_bool().ok_or("autoHideDock must be bool")?,
        "taskbarMode" => {
            let m = value.as_str().ok_or("taskbarMode must be a string")?;
            if !matches!(m, "completely_hidden" | "auto_hide" | "native") {
                return Err("taskbarMode must be completely_hidden, auto_hide, or native".into());
            }
            s.taskbar_mode = m.to_string();
        }
        "captureVisible" => s.capture_visible = value.as_bool().ok_or("captureVisible must be bool")?,
        "gameMode" => s.game_mode = value.as_bool().ok_or("gameMode must be bool")?,
        "doNotDisturb" => s.do_not_disturb = value.as_bool().ok_or("doNotDisturb must be bool")?,
        "accent" => s.accent = value.as_str().ok_or("accent must be a hex string")?.to_string(),
        "barTextColor" => s.bar_text_color = value.as_str().ok_or("barTextColor must be a string")?.to_string(),
        "spotlightSearch" => s.spotlight_search = value.as_bool().ok_or("spotlightSearch must be bool")?,
        "solidMaximized" => s.solid_maximized = value.as_bool().ok_or("solidMaximized must be bool")?,
        "ecoMode" => s.eco_mode = value.as_bool().ok_or("ecoMode must be bool")?,
        _ => return Err(format!("unsupported setting '{key}'")),
    }
    Ok(())
}

fn dispatch_tool(host: &HostRef, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "get_status" => {
            let s = host.settings();
            let a = audio::latest();
            Ok(json!({
                "version": env!("CARGO_PKG_VERSION"),
                "theme": s.theme,
                "position": s.position,
                "taskbarMode": s.taskbar_mode,
                "captureVisible": s.capture_visible,
                "glassStatus": crate::graphics::status(),
                "volume": a.volume,
                "muted": a.muted,
                "spatialAudio": a.spatial_active,
            }))
        }
        "get_settings" => serde_json::to_value(host.settings()).map_err(|e| e.to_string()),
        "set_setting" => {
            let key = args.get("key").and_then(|v| v.as_str()).ok_or("missing 'key'")?;
            let val = args.get("value").ok_or("missing 'value'")?;
            let mut next = host.settings();
            apply_setting(&mut next, key, val)?;
            next.save(host.db())?;
            let emitted = serde_json::to_value(&next).unwrap_or_default();
            host.set_settings(next);
            host.emit("settings", emitted);
            Ok(json!({ "ok": true, "key": key }))
        }
        "run_action" => {
            let action = args.get("action").and_then(|v| v.as_str()).ok_or("missing 'action'")?;
            match action {
                "volume" => {
                    let v = args.get("value").and_then(|v| v.as_u64()).ok_or("volume requires 0..=100")? as u32;
                    audio::set_volume(v.min(100))?;
                }
                "mute" => {
                    let m = args.get("value").and_then(|v| v.as_bool());
                    audio::set_mute(m)?;
                }
                "brightness" => {
                    let v = args.get("value").and_then(|v| v.as_u64()).ok_or("brightness requires 0..=100")? as u32;
                    for d in brightness::list() {
                        let _ = brightness::set(&d.id, v.min(100));
                    }
                }
                "screens_off" => brightness::turn_screens_off()?,
                "media_toggle" => media_smtc::send(media_smtc::MediaCommand::TogglePlayPause)?,
                "media_next" => media_smtc::send(media_smtc::MediaCommand::Next)?,
                "media_prev" => media_smtc::send(media_smtc::MediaCommand::Previous)?,
                other => return Err(format!("unknown action '{other}'")),
            }
            Ok(json!({ "ok": true, "action": action }))
        }
        other => Err(format!("unknown tool '{other}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpc_initialize_and_tools_list_follow_mcp_spec() {
        let init = handle_rpc(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#, |_, _| unreachable!()).unwrap();
        let v: Value = serde_json::from_str(&init).unwrap();
        assert_eq!(v["result"]["serverInfo"]["name"], "lucent-obsidian");

        let list = handle_rpc(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#, |_, _| unreachable!()).unwrap();
        let v: Value = serde_json::from_str(&list).unwrap();
        let tools = v["result"]["tools"].as_array().unwrap();
        assert!(tools.iter().any(|t| t["name"] == "get_status"));
        assert!(tools.iter().any(|t| t["name"] == "set_setting"));

        // Notifications return no response body.
        assert!(handle_rpc(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, |_, _| unreachable!()).is_none());
    }

    #[test]
    fn apply_setting_enforces_allowlist_and_validation() {
        let mut s = crate::storage::settings::Settings::default();
        apply_setting(&mut s, "theme", &json!("obsidian")).unwrap();
        assert_eq!(s.theme, "obsidian");
        apply_setting(&mut s, "position", &json!("top")).unwrap();
        assert_eq!(s.position, "top");
        assert!(apply_setting(&mut s, "position", &json!("center")).is_err());
        assert!(apply_setting(&mut s, "customCss", &json!("body{}")).is_err());
        assert!(apply_setting(&mut s, "mcpPort", &json!(80)).is_err());
    }
}
