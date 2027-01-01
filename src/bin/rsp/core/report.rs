use super::preferences::accent;
use crossterm::event::KeyCode;
use ratatui::{prelude::*, widgets::*};
mod inline;
const BAR: Color = Color::Rgb(49, 50, 68);
fn row(r: Rect, y: u16) -> Rect {
    Rect::new(r.x, r.y + y, r.width, 1)
}
fn bar(f: &mut Frame, area: Rect, label: &str) {
    f.render_widget(Paragraph::new(label).bg(BAR).fg(accent()).bold(), area)
}

/// Cache the natural width and wrap long rows on viewport changes only.
pub struct Report {
    opening: Option<std::time::Instant>,
    lines: Vec<String>,
    width: usize,
    wrapped: Vec<String>,
    columns: u16,
    top: usize,
    page: usize,
}
impl Report {
    pub fn replace(&mut self, lines: Vec<String>) {
        let top = self.top;
        *self = Self::new(lines);
        self.top = top;
    }
    pub fn new(lines: Vec<String>) -> Self {
        let width = lines
            .iter()
            .map(|s| Line::from(s.as_str()).width())
            .max()
            .unwrap_or_default();
        Self {
            opening: None,
            lines,
            width,
            wrapped: vec![],
            columns: 0,
            top: 0,
            page: 1,
        }
    }
    pub fn dimensions(&self) -> (u16, u16) {
        (
            (self.width + 4).clamp(36, u16::MAX as usize) as u16,
            self.lines.len().clamp(1, 65530) as u16 + 5,
        )
    }
    pub fn preferred(&mut self, available: u16) -> (u16, u16) {
        let (width, _) = self.dimensions();
        self.wrap(width.min(available).saturating_sub(4).max(1));
        (width, self.wrapped.len().clamp(1, 65530) as u16 + 5)
    }
    fn wrap(&mut self, columns: u16) {
        if self.columns == columns {
            return;
        }
        self.columns = columns;
        self.wrapped.clear();
        for line in &self.lines {
            if line.len() <= columns as usize {
                self.wrapped.push(line.clone());
                continue;
            }
            let mut out = String::new();
            let mut used = 0;
            for g in Line::from(line.as_str()).styled_graphemes(Style::default()) {
                let width = Span::raw(g.symbol).width();
                if used + width > columns as usize && used > 0 {
                    self.wrapped.push(std::mem::take(&mut out));
                    used = 0
                }
                out.push_str(g.symbol);
                used += width;
            }
            self.wrapped.push(out)
        }
    }
    pub fn scroll(&mut self, key: KeyCode) {
        use KeyCode::*;
        let end = self.wrapped.len().saturating_sub(self.page);
        self.top = match key {
            Up => self.top.saturating_sub(1),
            Down => self.top + 1,
            Home => 0,
            End => end,
            PageUp => self.top.saturating_sub(self.page),
            PageDown => self.top + self.page,
            _ => self.top,
        }
        .min(end)
    }
    pub fn draw(&mut self, f: &mut Frame, r: Rect, title: &str, hint: &str) {
        if r.width < 4 || r.height < 4 {
            return;
        }
        self.wrap(r.width - 2);
        self.page = r.height as usize - 3;
        self.top = self.top.min(self.wrapped.len().saturating_sub(self.page));
        bar(f, row(r, 0), title);
        f.render_widget(Paragraph::new(hint), row(r, 1));
        self.draw_rows(f, r.y + 2, r.x + 1);
        self.footer(f, row(r, r.height - 1));
    }
    fn draw_rows(&self, f: &mut Frame, y: u16, x: u16) {
        for (i, line) in self
            .wrapped
            .iter()
            .skip(self.top)
            .take(self.page)
            .enumerate()
        {
            f.render_widget(
                Paragraph::new(line.as_str()).fg({
                    let text = line.to_ascii_lowercase();
                    if text.contains("failed") || text.contains("error:") || text.contains("erreur")
                    {
                        super::preferences::PINK
                    } else if text.contains("warning") || text.contains("avertissement") {
                        Color::Rgb(249, 205, 117)
                    } else if text.ends_with(" active") {
                        super::preferences::MINT
                    } else {
                        super::preferences::TEXT
                    }
                }),
                Rect::new(x, y + i as u16, self.columns, 1),
            )
        }
    }
    fn footer(&self, f: &mut Frame, area: Rect) {
        let n = self.wrapped.len();
        let footer = format!(
            " ▲  {}–{} / {}  ▼",
            self.top + usize::from(n > 0),
            (self.top + self.page).min(n),
            n
        );
        f.render_widget(Paragraph::new(footer).centered().bg(BAR), area);
    }
}
