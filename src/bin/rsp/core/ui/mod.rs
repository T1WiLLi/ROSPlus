//! Immediate-mode controls. Geometry is rebuilt at draw time; only typed actions
//! and small view state survive between frames. No window owns a render thread.
use super::preferences::*;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph},
};
use std::cell::{Cell, RefCell};
mod layout;
mod widgets;
pub use layout::*;
pub use widgets::*;
pub const SURFACE: Color = Color::Rgb(22, 24, 38);
pub const CARD: Color = Color::Rgb(39, 42, 62);
pub const HOVER: Color = Color::Rgb(62, 66, 94);

thread_local! {
    static POINTER: Cell<Option<(u16,u16)>> = const {Cell::new(None)};
    static TIP: RefCell<String> = const {RefCell::new(String::new())};
}
/// Scope pointer feedback to the topmost application. Put hints on its border
/// so neither the widget nor the content underneath moves.
pub fn window(
    f: &mut Frame,
    outer: Rect,
    pointer: Option<(u16, u16)>,
    draw: impl FnOnce(&mut Frame),
) {
    POINTER.set(pointer);
    TIP.with_borrow_mut(String::clear);
    draw(f);
    POINTER.set(None);
    if pointer.is_none() || !hints() || outer.width < 12 || outer.height < 2 {
        return;
    }
    TIP.with_borrow(|tip| {
        if !tip.is_empty() {
            let r = Rect::new(
                outer.x + 2,
                outer.bottom() - 1,
                (Line::from(tip.as_str()).width() + 2).min(outer.width as usize - 4) as u16,
                1,
            );
            f.render_widget(Paragraph::new(format!(" {tip} ")).fg(TEXT).bg(BAR), r);
        }
    })
}
pub fn hot(r: Rect, tip: &str) -> bool {
    let hit = POINTER.get().is_some_and(|p| r.contains(p.into()));
    if hit && !tip.is_empty() {
        TIP.with_borrow_mut(|v| v.replace_range(.., tip.trim()))
    }
    hit
}
pub fn row(r: Rect, n: u16) -> Rect {
    Rect::new(r.x, r.y + n.min(r.height), r.width, u16::from(n < r.height))
}

pub struct Controls<T>(Vec<(Rect, T)>);
impl<T> Default for Controls<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<T: Copy> Controls<T> {
    pub fn clear(&mut self) {
        self.0.clear()
    }
    pub fn register(&mut self, r: Rect, id: T) {
        if !r.is_empty() {
            self.0.push((r, id))
        }
    }
    pub fn at(&self, e: MouseEvent) -> Option<T> {
        self.0
            .iter()
            .rev()
            .find(|(r, _)| r.contains((e.column, e.row).into()))
            .map(|v| v.1)
    }
    pub fn click(&self, e: MouseEvent) -> Option<T> {
        if e.kind == MouseEventKind::Down(MouseButton::Left) {
            self.at(e)
        } else {
            None
        }
    }
    pub fn button(&mut self, f: &mut Frame, r: Rect, id: T, label: &str, active: bool) {
        self.register(r, id);
        button(f, r, label, active, true);
    }
    #[cfg(test)]
    pub fn iter(&self) -> std::slice::Iter<'_, (Rect, T)> {
        self.0.iter()
    }
}

pub fn button(f: &mut Frame, r: Rect, label: &str, active: bool, enabled: bool) {
    let hover = enabled && hot(r, label);
    let (bg, fg) = if !enabled {
        (SURFACE, MUTED)
    } else if active {
        (accent(), SURFACE)
    } else if hover {
        (HOVER, Color::White)
    } else {
        (BAR, accent())
    };
    f.render_widget(
        Paragraph::new(label.trim()).centered().bold().bg(bg).fg(fg),
        r,
    )
}
pub fn text_input(f: &mut Frame, r: Rect, text: &str, placeholder: &str, editing: bool) {
    let cursor = if editing { "▏" } else { "" };
    let display = if text.is_empty() && !editing {
        placeholder
    } else {
        text
    };
    let width = r.width.saturating_sub(3) as usize;
    let tail = display
        .chars()
        .rev()
        .take(width)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<String>();
    let hovered = hot(r, placeholder);
    f.render_widget(
        Paragraph::new(format!(" {tail}{cursor}"))
            .bg(if hovered { HOVER } else { SURFACE })
            .fg(if editing {
                accent()
            } else if text.is_empty() {
                MUTED
            } else {
                TEXT
            }),
        r,
    )
}
pub fn sidebar(f: &mut Frame, r: Rect, line: Line, selected: bool, tip: &str) {
    let hover = hot(r, tip);
    let p = Paragraph::new(line).bg(if hover {
        HOVER
    } else if selected {
        BAR
    } else {
        SURFACE
    });
    f.render_widget(if selected { p.bold() } else { p }, r);
}
pub fn skeleton(f: &mut Frame, r: Rect) {
    let widths = [4, 3, 5, 2];
    for i in (0..r.height).step_by(2) {
        let n = r.width.saturating_sub(3) as usize * widths[i as usize / 2 % 4] / 6;
        f.render_widget(
            Paragraph::new(format!("  {}", "━".repeat(n))).fg(BAR),
            row(r, i),
        );
    }
}
pub fn wizard(f: &mut Frame, r: Rect, title: &str, current: usize, count: usize) {
    let [name, steps] = flex(
        r,
        [
            Constraint::Fill(1),
            Constraint::Length((count * 2 + 2) as u16),
        ],
        0,
    );
    f.render_widget(
        Paragraph::new(format!(" ‹  {title}"))
            .bold()
            .fg(accent())
            .bg(BAR),
        name,
    );
    let dots = Line::from(
        (0..count)
            .map(|i| {
                if i < current {
                    "● ".fg(MINT)
                } else if i == current {
                    "◉ ".fg(accent())
                } else {
                    "○ ".fg(MUTED)
                }
            })
            .collect::<Vec<_>>(),
    );
    f.render_widget(Paragraph::new(dots).bg(BAR), steps)
}
#[cfg(test)]
mod tests;
