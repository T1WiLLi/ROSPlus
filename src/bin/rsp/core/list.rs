use super::preferences::*;
use crossterm::event::{KeyCode, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{prelude::*, widgets::*};
pub fn size(v: u64) -> String {
    let mut n = v as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if n < 1000. || unit == "TB" {
            return format!("{n:.1} {unit}");
        }
        n /= 1000.;
    }
    unreachable!()
}

#[derive(Default)]
pub struct ListState {
    pub idx: usize,
    pub top: usize,
    len: usize,
    page: usize,
    pub notice: String,
}
impl ListState {
    pub fn viewport(&mut self, len: usize, page: usize) {
        self.len = len;
        self.page = page.max(1);
        self.idx = self.idx.min(len.saturating_sub(1));
        self.top = self
            .top
            .min(self.idx)
            .max((self.idx + 1).saturating_sub(self.page))
            .min(len.saturating_sub(self.page));
    }
    pub fn navigate(&mut self, k: KeyCode) {
        use KeyCode::*;
        let last = self.len.saturating_sub(1);
        let cursor = &mut self.idx;
        match k {
            Up => *cursor = cursor.saturating_sub(1),
            Down => *cursor = (*cursor + 1).min(last),
            PageUp => *cursor = cursor.saturating_sub(self.page),
            PageDown => *cursor = (*cursor + self.page).min(last),
            Home => *cursor = 0,
            End => *cursor = last,

            _ => {}
        }
    }
    pub fn click(
        &mut self,
        e: MouseEvent,
        r: Rect,
        header: KeyCode,
        select: KeyCode,
    ) -> Option<KeyCode> {
        use KeyCode::*;
        if !r.contains((e.column, e.row).into()) || r.height < 4 {
            return None;
        }
        let (x, y) = (e.column - r.x, e.row - r.y);
        match e.kind {
            MouseEventKind::ScrollUp => Some(Up),
            MouseEventKind::ScrollDown => Some(Down),
            MouseEventKind::Down(MouseButton::Left) if y == 0 => Some(header),
            MouseEventKind::Down(MouseButton::Left) if y == r.height - 1 => {
                Some(if x < r.width / 2 { PageUp } else { PageDown })
            }
            MouseEventKind::Down(MouseButton::Left) if y >= 2 => {
                let idx = self.top + usize::from(y - 2);
                if idx < self.len {
                    self.idx = idx;
                    Some(select)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    pub fn draw(
        &mut self,
        f: &mut Frame,
        r: Rect,
        title: String,
        subtitle: String,
        lines: Vec<Line>,
    ) {
        self.draw_rows(f, r, title, subtitle, lines.into_iter())
    }
    /// Let large lists format only the rows visible in this frame.
    pub fn draw_rows<'a>(
        &mut self,
        f: &mut Frame,
        r: Rect,
        title: String,
        subtitle: String,
        lines: impl ExactSizeIterator<Item = Line<'a>>,
    ) {
        f.render_widget(Block::new().bg(BG).fg(TEXT), r);
        if r.height < 4 || r.width < 10 {
            return;
        }
        let [head, hint, body, foot] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .areas(r);
        let accent = accent();
        self.len = lines.len();
        self.page = body.height as usize;
        self.idx = self.idx.min(self.len.saturating_sub(1));
        self.top = self
            .top
            .min(self.idx)
            .max((self.idx + 1).saturating_sub(self.page))
            .min(self.len.saturating_sub(self.page));
        let mut lines: Vec<_> = lines.skip(self.top).take(self.page).collect();
        if let Some(row) = lines.get_mut(self.idx - self.top) {
            *row = std::mem::take(row).bg(BAR).bold();
        }
        f.render_widget(Paragraph::new(title).bg(BAR).fg(accent).bold(), head);
        f.render_widget(Paragraph::new(subtitle).fg(MUTED).bg(super::ui::CARD), hint);
        if lines.is_empty() {
            lines.push(Line::from(tr("common.no_items")).fg(MUTED))
        }
        for (i, line) in lines.into_iter().enumerate() {
            let rect = super::ui::row(body, i as u16);
            let selected = self.idx == self.top + i;
            let bg = if super::ui::hot(rect, "") {
                super::ui::HOVER
            } else if selected {
                BAR
            } else if i % 2 == 0 {
                super::ui::SURFACE
            } else {
                BG
            };
            f.render_widget(Paragraph::new(line.bg(bg)), rect);
        }
        let footer = if self.notice.is_empty() {
            format!(
                " ▲   {}–{} / {}   ▼",
                usize::from(self.len > 0) + self.top,
                (self.top + self.page).min(self.len),
                self.len
            )
        } else {
            self.notice.clone()
        };
        f.render_widget(Paragraph::new(footer).centered().bg(BAR).fg(MUTED), foot);
    }
}
