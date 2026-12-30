//! Center-screen floating Glass Spotlight Search (#293).
//!
//! Opt-in floating launcher (`Settings::spotlight_search`, opened via Alt+Space or Win-key search)
//! rendered as a centered glass `Panel` on the active monitor. Reuses Lucent's app index, `calc`,
//! `say` (power timers, screens off, volume, brightness, themes), URLs, and web search.

use lucent_core::i18n::{Lang, bi};
use lucent_core::win32::app_search::{self, AppHit};
use lucent_core::win32::power::PowerAction;
use lucent_render::{Gpu, Quad};
use windows::Win32::Foundation::RECT;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;

use crate::overlay;
use crate::panel::{Panel, Style};
use crate::ui::paint::Align;
use crate::widgets::caret::Caret;
use crate::widgets::data::Data;
use crate::widgets::say;
use crate::widgets::ui::{KeyIn, Ui, glyph};
use crate::widgets::Act;

const W: f32 = 580.0;
const FIELD_H: f32 = 44.0;
const ROW_H: f32 = 38.0;
const MAX_ROWS: usize = 8;
const PAD: f32 = 14.0;
const RADIUS: f32 = 22.0;

#[derive(Clone, Debug)]
enum Hit {
    Calc(String),
    Say { title: String, act: Act },
    App { name: String, path: String },
    Url(String),
    Web(String),
}

impl Hit {
    fn title(&self, lang: Lang) -> String {
        match self {
            Hit::Calc(r) => format!("= {r}"),
            Hit::Say { title, .. } => title.clone(),
            Hit::App { name, .. } => name.clone(),
            Hit::Url(u) => u.clone(),
            Hit::Web(q) => bi(lang, "Rechercher sur le web : {q}", "Search the web: {q}").replace("{q}", q),
        }
    }

    fn sub(&self, lang: Lang) -> &'static str {
        match self {
            Hit::Calc(_) => bi(lang, "Calculatrice · Entrée pour copier", "Calculator · Enter to copy"),
            Hit::Say { .. } => bi(lang, "Commande Lucent", "Lucent command"),
            Hit::App { .. } => bi(lang, "Application", "Application"),
            Hit::Url(_) => bi(lang, "Ouvrir l'adresse", "Open URL"),
            Hit::Web(_) => bi(lang, "Recherche web", "Web search"),
        }
    }

    fn icon(&self) -> char {
        match self {
            Hit::Calc(_) => '\u{E8EF}',
            Hit::Say { .. } => '\u{E756}',
            Hit::App { .. } => '\u{E71D}',
            Hit::Url(_) => '\u{E774}',
            Hit::Web(_) => glyph::SEARCH,
        }
    }

    fn act(self) -> Act {
        match self {
            Hit::Calc(r) => Act::CopyText(r),
            Hit::Say { act, .. } => act,
            Hit::App { path, .. } => Act::Launch(path),
            Hit::Url(u) => {
                let url = if u.starts_with("http://") || u.starts_with("https://") { u } else { format!("https://{u}") };
                Act::Open(url)
            }
            Hit::Web(q) => {
                let enc: String = q
                    .bytes()
                    .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
                    .collect();
                Act::Open(format!("https://www.google.com/search?q={enc}"))
            }
        }
    }
}

fn looks_like_url(q: &str) -> bool {
    if q.is_empty() || q.contains(' ') {
        return false;
    }
    let rest = q.strip_prefix("https://").or_else(|| q.strip_prefix("http://")).unwrap_or(q);
    let host = rest.split('/').next().unwrap_or("").split(':').next().unwrap_or("");
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'))
}

fn build_hits(q: &str, lang: Lang, apps: &[AppHit]) -> Vec<Hit> {
    let q = q.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(res) = lucent_core::calc::eval(q) {
        out.push(Hit::Calc(res));
    }
    for s in say::rows(q, lang).into_iter().take(2) {
        // Avoid duplicating calculator results returned by `say::rows`.
        if !matches!(s.act, Act::CopyText(_)) {
            out.push(Hit::Say { title: s.title, act: s.act });
        }
    }
    for a in apps.iter().take(MAX_ROWS) {
        out.push(Hit::App { name: a.name.clone(), path: a.path.clone() });
    }
    let lower = q.to_ascii_lowercase();
    if lower == "lock" || lower == "verrouiller" {
        out.push(Hit::Say { title: bi(lang, "Verrouiller", "Lock").into(), act: Act::Power(PowerAction::Lock) });
    }
    if looks_like_url(q) {
        out.push(Hit::Url(q.to_string()));
    }
    if out.len() < MAX_ROWS {
        out.push(Hit::Web(q.to_string()));
    }
    out.truncate(MAX_ROWS);
    out
}

fn card_height(rows: usize) -> f32 {
    PAD * 2.0 + FIELD_H + if rows == 0 { 0.0 } else { 10.0 + rows as f32 * ROW_H }
}

pub struct Spotlight {
    pub panel: Panel,
    query: String,
    caret: Caret,
    hits: Vec<Hit>,
    sel: usize,
    work: RECT,
}

impl Spotlight {
    pub fn new(event_loop: &ActiveEventLoop, gpus: &mut Vec<Gpu>, work: RECT, scale: f64, lang: Lang, exclude: bool) -> Result<Spotlight, String> {
        let h = card_height(0);
        let pos = centered_pos(work, (W, h), scale);
        let mut panel = Panel::new(event_loop, gpus, pos, (W, h), RADIUS, lang, "LucentObsidianSpotlight", exclude)?;
        panel.scale = scale;
        panel.matte = true;
        panel.place(pos);
        overlay::set_focusable(panel.hwnd, true);
        panel.show();
        overlay::take_foreground(panel.hwnd);
        Ok(Spotlight { panel, query: String::new(), caret: Caret::default(), hits: Vec::new(), sel: 0, work })
    }

    fn resize_to_hits(&mut self) {
        let h = card_height(self.hits.len());
        if (self.panel.card.1 - h).abs() > 0.5 {
            self.panel.card.1 = h;
            let pos = centered_pos(self.work, self.panel.card, self.panel.scale);
            self.panel.place(pos);
        }
        self.panel.redraw();
    }

    /// Handle a window event; returns `(close, Option<Act>, Option<search_query>)`.
    pub fn window_event(&mut self, event: WindowEvent, key: Option<KeyIn>, lang: Lang) -> (bool, Option<Act>, Option<String>) {
        if let WindowEvent::Focused(false) = event {
            return (true, None, None);
        }
        let changed = self.panel.window_event(&event, key);
        if changed {
            self.panel.redraw();
        }
        let mut close = false;
        let mut run = None;
        let mut query_changed = None;
        let keys: Vec<KeyIn> = std::mem::take(&mut self.panel.input.keys);
        for k in keys {
            match k {
                KeyIn::Escape => close = true,
                KeyIn::Up if !self.hits.is_empty() => {
                    self.sel = if self.sel == 0 { self.hits.len() - 1 } else { self.sel - 1 };
                    self.panel.redraw();
                }
                KeyIn::Down if !self.hits.is_empty() => {
                    self.sel = (self.sel + 1) % self.hits.len();
                    self.panel.redraw();
                }
                KeyIn::Enter => {
                    if let Some(hit) = self.hits.get(self.sel).cloned() {
                        run = Some(hit.act());
                        close = true;
                    }
                }
                other => {
                    let prev = self.query.clone();
                    self.caret.key(&mut self.query, &other);
                    if self.query != prev {
                        self.sel = 0;
                        let local = app_search::search(&self.query);
                        self.hits = build_hits(&self.query, lang, &local);
                        self.resize_to_hits();
                        query_changed = Some(self.query.clone());
                    }
                }
            }
        }
        (close, run, query_changed)
    }

    /// Draw the Spotlight card; returns `(close, Option<Act>)` if a result row was clicked.
    pub fn draw(&mut self, style: &Style, data: &Data) -> (bool, Option<Act>) {
        let mut picked = None;
        let (query, caret, hits, sel, lang) = (&self.query, &mut self.caret, &self.hits, &mut self.sel, style.lang);
        let _ = self.panel.draw(style, data, |ui: &mut Ui, card: [f32; 4]| {
            let (text_c, muted_c, accent, fill) = (ui.t().text, ui.t().muted, ui.t().accent, ui.t().card_hover);
            let field = [card[0] + PAD, card[1] + PAD, card[2] - 2.0 * PAD, FIELD_H];
            let placeholder = bi(lang, "Rechercher apps, calculs, commandes…", "Search apps, math, commands…");
            ui.text_field(field, query, placeholder, Some(caret), 16.0);
            let mut y = field[1] + FIELD_H + 10.0;
            for (k, hit) in hits.iter().enumerate() {
                let row = [card[0] + PAD, y, card[2] - 2.0 * PAD, ROW_H];
                if ui.hovered(row) {
                    *sel = k;
                }
                if k == *sel {
                    ui.quad(Quad::new(row[0], row[1], row[2], row[3], fill).radius(10.0).border(1.0, accent));
                }
                if ui.clicked(row) {
                    picked = Some(hit.clone().act());
                }
                let cy = row[1] + row[3] / 2.0;
                ui.glyph(hit.icon(), 15.0, ui.at(row, 10.0, 18.0) + 9.0, cy, if k == *sel { accent } else { muted_c });
                let tw = row[2] - 42.0;
                ui.label(&hit.title(lang), 13.5, 500, ui.at(row, 36.0, tw), tw, cy - 6.0, Align::Start, text_c);
                ui.label(hit.sub(lang), 11.0, 400, ui.at(row, 36.0, tw), tw, cy + 9.0, Align::Start, muted_c);
                y += ROW_H;
            }
        });
        (picked.is_some(), picked)
    }
}

fn centered_pos(work: RECT, card: (f32, f32), scale: f64) -> (i32, i32) {
    let w = (card.0 as f64 * scale).round() as i32;
    let x = work.left + ((work.right - work.left - w) / 2).max(0);
    // Upper-third placement like macOS Spotlight so growing results stay centered.
    let y = work.top + ((work.bottom - work.top) as f64 * 0.22).round() as i32;
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spotlight_hits_rank_math_commands_apps_and_urls() {
        let hits = build_hits("2 + 2 * 5", Lang::En, &[]);
        assert!(matches!(hits.first(), Some(Hit::Calc(r)) if r == "12"));

        let hits = build_hits("turn screens off", Lang::En, &[]);
        assert!(hits.iter().any(|h| matches!(h, Hit::Say { act: Act::ScreensOff, .. })));

        let hits = build_hits("github.com", Lang::En, &[]);
        assert!(hits.iter().any(|h| matches!(h, Hit::Url(u) if u == "github.com")));
        assert!(build_hits("   ", Lang::En, &[]).is_empty());
    }
}
