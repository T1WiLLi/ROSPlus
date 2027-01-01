use super::*;
use crossterm::event::KeyCode;
use ratatui::widgets::Sparkline;

pub fn toggle_switch(f: &mut Frame, r: Rect, on: bool, selected: bool) {
    let label = if on { " ━● " } else { " ●─ " };
    let bg = if selected || hot(r, "") { HOVER } else { CARD };
    let word = tr(if on { "common.on" } else { "common.off" });
    f.render_widget(
        Paragraph::new(format!("{label}{word}"))
            .fg(if on { MINT } else { MUTED })
            .bg(bg)
            .bold(),
        r,
    )
}
pub fn chart(f: &mut Frame, r: Rect, values: &[u64], peak: u64, color: Color) {
    let mut data = vec![0; r.width as usize];
    let n = values.len().min(data.len());
    data[r.width as usize - n..].copy_from_slice(&values[values.len() - n..]);
    f.render_widget(
        Sparkline::default()
            .data(&data)
            .max(peak.max(1))
            .style(Style::default().fg(color)),
        r,
    )
}
impl<T: Copy> Controls<T> {
    pub fn tabs(&mut self, f: &mut Frame, r: Rect, items: &[(T, &str)], active: usize) {
        if items.is_empty() {
            return;
        }
        let n = items.len() as u32;
        for (i, &(id, label)) in items.iter().enumerate() {
            let x = |j: usize| r.x + (r.width as u32 * j as u32 / n) as u16;
            self.button(
                f,
                Rect::new(x(i), r.y, x(i + 1) - x(i), r.height),
                id,
                label,
                active == i,
            )
        }
    }
}
/// A popup list with bounded placement, keyboard focus and outside dismissal.
/// The owner supplies the choices each frame, keeping translated labels fresh.
pub struct ContextMenu {
    anchor: Rect,
    pub selected: usize,
    len: usize,
    hits: Controls<usize>,
}
pub enum Choice {
    Pick(usize),
    Dismiss,
    Wait,
}
impl ContextMenu {
    pub fn new(anchor: Rect, len: usize, selected: usize) -> Self {
        Self {
            anchor,
            len,
            selected: selected.min(len.saturating_sub(1)),
            hits: Default::default(),
        }
    }
    pub fn key(&mut self, key: KeyCode) -> Choice {
        use KeyCode::*;
        let n = self.len.max(1);
        match key {
            Esc | Backspace => return Choice::Dismiss,
            Enter | Char(' ') if self.len > 0 => return Choice::Pick(self.selected),
            Tab | Down | Right => self.selected = (self.selected + 1) % n,
            BackTab | Up | Left => self.selected = (self.selected + n - 1) % n,
            Home => self.selected = 0,
            End => self.selected = n - 1,
            _ => {}
        }
        Choice::Wait
    }
    pub fn mouse(&mut self, e: MouseEvent) -> Choice {
        match e.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.hits.at(e).map_or(Choice::Dismiss, Choice::Pick)
            }
            MouseEventKind::Down(_) => Choice::Dismiss,
            MouseEventKind::Moved => {
                if let Some(i) = self.hits.at(e) {
                    self.selected = i
                }
                Choice::Wait
            }
            MouseEventKind::ScrollUp => self.key(KeyCode::Up),
            MouseEventKind::ScrollDown => self.key(KeyCode::Down),
            _ => Choice::Wait,
        }
    }
    pub fn draw(&mut self, f: &mut Frame, bounds: Rect, labels: &[&str]) {
        self.popup(f, bounds, "", labels)
    }
    pub fn anchor(&mut self, r: Rect) {
        self.anchor = r
    }
    pub fn popup(&mut self, f: &mut Frame, bounds: Rect, title: &str, labels: &[&str]) {
        self.hits.clear();
        if bounds.width < 3 || bounds.height < 3 || labels.is_empty() {
            return;
        }
        let w = (labels
            .iter()
            .map(|s| Line::from(*s).width())
            .max()
            .unwrap_or(0)
            + 6)
        .max(18)
        .min(bounds.width as usize) as u16;
        let h = (labels.len() + 2).min(bounds.height as usize) as u16;
        let x = self.anchor.x.clamp(bounds.x, bounds.right() - w);
        let y = if self.anchor.bottom() <= bounds.bottom() - h {
            self.anchor.bottom().max(bounds.y)
        } else {
            self.anchor
                .y
                .saturating_sub(h)
                .clamp(bounds.y, bounds.bottom() - h)
        };
        let area = Rect::new(x, y, w, h);
        f.render_widget(ratatui::widgets::Clear, area);
        f.render_widget(
            Block::bordered()
                .title(title)
                .border_type(ratatui::widgets::BorderType::Rounded)
                .border_style(Style::new().fg(accent()))
                .bg(SURFACE),
            area,
        );
        let page = h as usize - 2;
        let first = (self.selected + 1).saturating_sub(page);
        for (i, label) in labels.iter().enumerate().skip(first).take(page) {
            let line = Rect::new(x + 1, y + 1 + (i - first) as u16, w - 2, 1);
            self.hits.register(line, i);
            let selected = self.selected == i;
            sidebar(
                f,
                line,
                Line::from(format!(" {} {label}", if selected { "▸" } else { " " }))
                    .fg(if selected { accent() } else { TEXT }),
                selected,
                label,
            )
        }
    }
}
impl<T: Copy + PartialEq> Controls<T> {
    /// One source of geometry for column labels, sort state and pointer input.
    pub fn sort_header(
        &mut self,
        f: &mut Frame,
        area: Rect,
        columns: &[(T, Rect, &str, bool)],
        selected: T,
    ) {
        for &(id, r, label, desc) in columns {
            let r = r.intersection(area);
            self.register(r, id);
            let active = selected == id;
            let arrow = if !active {
                " "
            } else if desc {
                "↓"
            } else {
                "↑"
            };
            let hover = hot(r, tr("ui.sort"));
            f.render_widget(
                Paragraph::new(format!(" {label} {arrow}"))
                    .bg(if hover { HOVER } else { CARD })
                    .fg(if active { accent() } else { TEXT })
                    .bold(),
                r,
            );
        }
    }
}
