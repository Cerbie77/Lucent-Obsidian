//! Opt-in local AI Tool Registry for Ollama, LM Studio, and Bionic / OpenAI-compatible models.
//! Every tool call is parsed strictly and carries a `requires_confirm` flag so destructive or
//! system-changing actions always show a confirmation card before running.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub requires_confirm: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolCall {
    Calc { expression: String },
    SummarizeClipboard,
    ListWindows,
    PowerTimer { action: String, minutes: u32 },
    SnapActive { position: String },
}

pub const TOOLS: &[ToolSpec] = &[
    ToolSpec { name: "calc", description: "Evaluate math or unit conversions", requires_confirm: false },
    ToolSpec { name: "summarize_clipboard", description: "Read current plain-text clipboard entry for summarization", requires_confirm: false },
    ToolSpec { name: "list_windows", description: "List visible desktop windows", requires_confirm: false },
    ToolSpec { name: "snap_window", description: "Snap active window to left/right/top/bottom/maximize/center", requires_confirm: true },
    ToolSpec { name: "power_timer", description: "Schedule shutdown/restart/sleep timer (1..=480 min)", requires_confirm: true },
];

impl ToolCall {
    pub fn requires_confirm(&self) -> bool {
        matches!(self, ToolCall::PowerTimer { .. } | ToolCall::SnapActive { .. })
    }
}

/// Parses and validates a structured `{ "tool": "...", "args": { ... } }` payload. Pure.
pub fn parse_tool_call(v: &Value) -> Option<ToolCall> {
    let name = v.get("tool").and_then(Value::as_str)?;
    let args = v.get("args").unwrap_or(&Value::Null);
    match name {
        "calc" => {
            let expression = args.get("expression").and_then(Value::as_str)?.trim().to_string();
            (!expression.is_empty() && expression.len() <= 160).then_some(ToolCall::Calc { expression })
        }
        "summarize_clipboard" => Some(ToolCall::SummarizeClipboard),
        "list_windows" => Some(ToolCall::ListWindows),
        "snap_window" => {
            let position = args.get("position").and_then(Value::as_str)?.trim().to_ascii_lowercase();
            matches!(position.as_str(), "left" | "right" | "top" | "bottom" | "maximize" | "center").then_some(ToolCall::SnapActive { position })
        }
        "power_timer" => {
            let action = args.get("action").and_then(Value::as_str)?.trim().to_ascii_lowercase();
            let minutes = args.get("minutes").and_then(Value::as_u64)? as u32;
            (matches!(action.as_str(), "shutdown" | "restart" | "sleep") && (1..=480).contains(&minutes))
                .then_some(ToolCall::PowerTimer { action, minutes })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tool_calls_validate_and_require_confirm_appropriately() {
        let calc = parse_tool_call(&json!({ "tool": "calc", "args": { "expression": "12 * 12" } })).unwrap();
        assert!(!calc.requires_confirm());
        let timer = parse_tool_call(&json!({ "tool": "power_timer", "args": { "action": "shutdown", "minutes": 30 } })).unwrap();
        assert!(timer.requires_confirm());
        assert!(parse_tool_call(&json!({ "tool": "power_timer", "args": { "action": "format", "minutes": 30 } })).is_none());
        assert!(parse_tool_call(&json!({ "tool": "power_timer", "args": { "action": "shutdown", "minutes": 999 } })).is_none());
        assert!(parse_tool_call(&json!({ "tool": "snap_window", "args": { "position": "left" } })).unwrap().requires_confirm());
    }
}
