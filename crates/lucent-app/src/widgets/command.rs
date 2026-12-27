//! Custom script / CLI tile (`command`): runs a user-configured PowerShell command on an interval
//! with `CREATE_NO_WINDOW`, a 5 s timeout, and a 16 KB stdout cap. Parses either JSON
//! `{ "label": "...", "value": "...", "color": "#rrggbb", "progress": 0..100 }` or the first non-empty line.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lucent_render::{Quad, Rgba};
use parking_lot::Mutex;
use serde_json::Value;

use super::caret::Caret;
use super::ui::{KeyIn, RED, Ui, glyph};
use super::{Act, Cx, DockWidget, Span, option_choice, span_width};
use crate::ui::paint::Align;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CMD_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_STDOUT: u64 = 16 * 1024;
const DEFAULT_INTERVAL_SECS: u64 = 30;

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    (id == "command").then(|| Box::new(CommandWidget::default()) as Box<dyn DockWidget>)
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Output {
    label: Option<String>,
    value: String,
    color: Option<Rgba>,
    progress: Option<f32>,
    error: Option<String>,
}

#[derive(Default)]
struct ResultState {
    running: bool,
    last_cmd: String,
    last_run: Option<Instant>,
    output: Output,
}

#[derive(Default)]
struct CommandWidget {
    draft: String,
    synced_cmd: String,
    caret: Caret,
    state: Arc<Mutex<ResultState>>,
}

fn parse_interval(raw: Option<&str>) -> u64 {
    raw.and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(DEFAULT_INTERVAL_SECS).clamp(5, 3600)
}

fn json_value_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Parses JSON `{ label, value, color, progress }` or falls back to the first non-empty line.
fn parse_output(raw: &str) -> Output {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Output { value: "–".into(), ..Output::default() };
    }
    if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(trimmed) {
        let label = map.get("label").and_then(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let value = map.get("value").and_then(json_value_text).filter(|s| !s.is_empty()).unwrap_or_else(|| "–".into());
        let color = map.get("color").and_then(Value::as_str).and_then(crate::ui::theme::hex);
        let progress = map.get("progress").and_then(Value::as_f64).map(|p| (p as f32 / 100.0).clamp(0.0, 1.0));
        return Output { label, value, color, progress, error: None };
    }
    let first = trimmed.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("–");
    let clipped: String = first.chars().take(80).collect();
    Output { value: clipped, ..Output::default() }
}

fn run_command(cmd: &str) -> Output {
    let mut child = match Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return Output { value: "err".into(), error: Some(e.to_string()), ..Output::default() },
    };
    let mut stdout = child.stdout.take();
    let deadline = Instant::now() + CMD_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Output { value: "timeout".into(), error: Some("command timed out".into()), ..Output::default() };
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => break Err(e),
        }
    };
    let mut buf = Vec::new();
    if let Some(mut out) = stdout.take() {
        let _ = out.by_ref().take(MAX_STDOUT).read_to_end(&mut buf);
    }
    if let Err(e) = status {
        return Output { value: "err".into(), error: Some(e.to_string()), ..Output::default() };
    }
    let text = String::from_utf8_lossy(&buf);
    parse_output(&text)
}

fn spawn_run(cmd: String, state: Arc<Mutex<ResultState>>) {
    {
        let mut s = state.lock();
        if s.running {
            return;
        }
        s.running = true;
        s.last_cmd = cmd.clone();
        s.last_run = Some(Instant::now());
    }
    let _ = std::thread::Builder::new().name("lucent-cmd".into()).spawn(move || {
        let output = run_command(&cmd);
        let mut s = state.lock();
        s.output = output;
        s.running = false;
    });
}

impl CommandWidget {
    fn maybe_poll(&self, cx: &Cx, ui: &mut Ui, force: bool) {
        let cmd = cx.opt("cmd").unwrap_or("").trim();
        if cmd.is_empty() {
            return;
        }
        let interval = Duration::from_secs(parse_interval(cx.opt("interval")));
        let should_run = {
            let s = self.state.lock();
            if s.running {
                ui.wake_in(0.25);
                return;
            }
            force || s.last_cmd != cmd || s.last_run.is_none_or(|t| t.elapsed() >= interval)
        };
        if should_run {
            spawn_run(cmd.to_string(), self.state.clone());
            ui.wake_in(0.25);
        } else if let Some(last) = self.state.lock().last_run {
            let left = interval.saturating_sub(last.elapsed()).as_secs_f32().max(0.5);
            ui.wake_in(left);
        }
    }
}

impl DockWidget for CommandWidget {
    fn width(&mut self, _cx: &Cx, _m: &mut dyn crate::dock::Measure, span: Span, size: &crate::ui::theme::Size) -> f32 {
        span_width(size, span)
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let cmd = cx.opt("cmd").unwrap_or("").trim();
        if ui.card(r, true) {
            if cmd.is_empty() {
                ui.toggle_flyout = true;
            } else {
                self.maybe_poll(cx, ui, true);
            }
        }
        self.maybe_poll(cx, ui, false);
        let cy = r[1] + r[3] / 2.0;
        let (text_c, muted, accent) = (cx.theme.text, cx.theme.muted, cx.theme.accent);
        if cmd.is_empty() {
            ui.glyph(glyph::CODE, 16.0, ui.at(r, 10.0, 16.0) + 8.0, cy, muted);
            if span != Span::One {
                let x = 32.0;
                let w = (r[2] - x - 10.0).max(0.0);
                ui.label(lucent_core::i18n::bi(cx.lang, "Commande", "Set command"), cx.size.small, 500, ui.at(r, x, w), w, cy, Align::Start, muted);
            }
            return;
        }
        let out = self.state.lock().output.clone();
        let tint = if out.error.is_some() { RED } else { out.color.unwrap_or(accent) };
        ui.glyph(glyph::CODE, 15.0, ui.at(r, 9.0, 15.0) + 7.5, cy, tint);
        let x = 29.0;
        let w = (r[2] - x - 9.0).max(0.0);
        if span == Span::One {
            ui.label(&out.value, cx.size.font, 600, ui.at(r, x, w), w, cy, Align::Start, text_c);
        } else if let Some(label) = out.label.as_deref() {
            ui.label(label, cx.size.small, 400, ui.at(r, x, w), w, cy - crate::widgets::ls(7.0), Align::Start, muted);
            ui.label(&out.value, cx.size.font, 600, ui.at(r, x, w), w, cy + crate::widgets::ls(7.0), Align::Start, text_c);
        } else {
            ui.label(&out.value, cx.size.font, 600, ui.at(r, x, w), w, cy, Align::Start, text_c);
        }
        if let Some(p) = out.progress {
            ui.quad(Quad::new(r[0] + 8.0, r[1] + r[3] - 4.0, (r[2] - 16.0).max(0.0), 2.0, cx.theme.track).radius(1.0));
            ui.quad(Quad::new(r[0] + 8.0, r[1] + r[3] - 4.0, (r[2] - 16.0).max(0.0) * p, 2.0, tint).radius(1.0));
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(320.0)
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let mut y = r[1];
        let cmd = cx.opt("cmd").unwrap_or("").trim();
        if !cmd.is_empty() {
            let (out, running, age_s) = {
                let s = self.state.lock();
                (s.output.clone(), s.running, s.last_run.map(|t| t.elapsed().as_secs()))
            };
            let title = if running {
                lucent_core::i18n::bi(cx.lang, "Exécution…", "Running…").to_string()
            } else if let Some(secs) = age_s {
                format!("{} ({secs}s)", lucent_core::i18n::bi(cx.lang, "Dernière sortie", "Last output"))
            } else {
                lucent_core::i18n::bi(cx.lang, "Dernière sortie", "Last output").to_string()
            };
            ui.label(&title, 11.5, 600, r[0], r[2] - 80.0, y + 10.0, Align::Start, cx.theme.muted);
            let (_, run_now) = ui.pill_button(if cx.rtl { r[0] } else { r[0] + r[2] }, y + 10.0, lucent_core::i18n::bi(cx.lang, "Exécuter", "Run now"), 11.0, !cx.rtl);
            if run_now {
                self.maybe_poll(cx, ui, true);
            }
            y += 24.0;
            let body = out.error.as_deref().unwrap_or(if out.value.is_empty() { "–" } else { out.value.as_str() });
            y += ui.wrapped(body, 12.0, 500, r[0], r[2], y, 16.0, if out.error.is_some() { RED } else { cx.theme.text }) + 10.0;
        }
        let opt_r = [r[0], y, r[2], r[3] - (y - r[1])];
        y + self.options(ui, opt_r) - r[1]
    }

    fn wants_focus(&self) -> bool {
        true
    }

    fn options(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let stored = cx.opt("cmd").unwrap_or("").to_string();
        if stored != self.synced_cmd {
            self.synced_cmd = stored.clone();
            self.draft = stored.clone();
            self.caret = Caret::default();
        }
        for k in ui.keys() {
            match k {
                KeyIn::Text(t) if self.draft.chars().count() + t.chars().count() > 240 => {}
                k => {
                    self.caret.key(&mut self.draft, &k);
                }
            }
        }
        let mut y = r[1];
        ui.label(lucent_core::i18n::bi(cx.lang, "Commande PowerShell", "PowerShell command"), 12.0, 600, r[0], r[2], y + 8.0, Align::Start, cx.theme.muted);
        y += 22.0;
        let field = [r[0], y, r[2], 28.0];
        ui.quad(Quad::new(field[0], field[1], field[2], field[3], cx.theme.track).radius(8.0));
        ui.edit_line(
            [field[0] + 8.0, field[1], field[2] - 16.0, field[3]],
            &self.draft,
            lucent_core::i18n::bi(cx.lang, "Coller une commande…", "Paste or enter command…"),
            Some(&mut self.caret),
            12.0,
        );
        y += 34.0;
        let btns = [
            (lucent_core::i18n::bi(cx.lang, "Coller", "Paste").to_string(), None, false),
            (lucent_core::i18n::bi(cx.lang, "Enregistrer", "Save").to_string(), None, true),
            (lucent_core::i18n::bi(cx.lang, "Effacer", "Clear").to_string(), None, false),
        ];
        match crate::settings::pills_in(ui, [r[0], y, r[2], 28.0], &btns, false, true) {
            Some(0) => {
                if let Some(clip) = crate::overlay::clipboard_text() {
                    let single = clip.lines().next().unwrap_or("").trim().chars().take(240).collect::<String>();
                    if !single.is_empty() {
                        self.draft = single;
                        self.caret = Caret::default();
                    }
                }
            }
            Some(1) => {
                let next = self.draft.trim().to_string();
                self.synced_cmd = next.clone();
                ui.act(Act::WidgetOption(cx.instance.to_string(), "cmd", next));
            }
            Some(2) => {
                self.draft.clear();
                self.synced_cmd.clear();
                self.caret = Caret::default();
                ui.act(Act::WidgetOption(cx.instance.to_string(), "cmd", String::new()));
            }
            _ => {}
        }
        y += 36.0;
        let cur = cx.opt("interval").unwrap_or("30");
        y += option_choice(
            ui,
            r,
            y,
            "interval",
            lucent_core::i18n::bi(cx.lang, "Intervalle", "Interval"),
            &[("5", "5 s"), ("15", "15 s"), ("30", "30 s"), ("60", "1 min"), ("300", "5 min")],
            cur,
        );
        y += ui.wrapped(
            lucent_core::i18n::bi(cx.lang, "Sortie JSON optionnelle : { label, value, color, progress }.", "Optional JSON output: { label, value, color, progress }."),
            10.5,
            400,
            r[0],
            r[2],
            y,
            14.0,
            cx.theme.faint,
        );
        y + 4.0 - r[1]
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_interval, parse_output};

    #[test]
    fn parses_json_and_plain_text_output() {
        let j = parse_output(r##"{"label":"VPN","value":"ON","color":"#30D158","progress":120}"##);
        assert_eq!(j.label.as_deref(), Some("VPN"));
        assert_eq!(j.value, "ON");
        assert!(j.color.is_some());
        assert_eq!(j.progress, Some(1.0));

        let n = parse_output(r#"{"value":42,"color":"bad"}"#);
        assert_eq!(n.value, "42");
        assert!(n.color.is_none());

        let plain = parse_output("\n  Up 4h  \nsecond line");
        assert_eq!(plain.label, None);
        assert_eq!(plain.value, "Up 4h");

        assert_eq!(parse_output("   ").value, "–");
    }

    #[test]
    fn clamps_interval_bounds() {
        assert_eq!(parse_interval(Some("1")), 5);
        assert_eq!(parse_interval(Some("99999")), 3600);
        assert_eq!(parse_interval(Some("60")), 60);
        assert_eq!(parse_interval(None), 30);
    }
}
