//! Modal overlay. Only the owner receives the answer, and cancellation is the default.
use crate::core::{metrics::safe, preferences::tr};
use crossterm::event::{Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::{prelude::*, widgets::*};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Error,
    Warning,
    Confirm,
}
pub struct Popup {
    kind: Kind,
    message: String,
    yes: bool,
}
impl Popup {
    fn new(kind: Kind, message: impl AsRef<str>) -> Self {
        Self {
            kind,
            message: safe(message.as_ref()),
            yes: false,
        }
    }
    pub fn error(message: impl AsRef<str>) -> Self {
        Self::new(Kind::Error, message)
    }
    pub fn warning(message: impl AsRef<str>) -> Self {
        Self::new(Kind::Warning, message)
    }
    pub fn confirm(message: impl AsRef<str>) -> Self {
        Self::new(Kind::Confirm, message)
    }
    fn area(a: Rect) -> Rect {
        let w = a.width.min(56);
        let h = a.height.min(10);
        Rect::new(a.x + (a.width - w) / 2, a.y + (a.height - h) / 2, w, h)
    }
    fn buttons(a: Rect) -> [Rect; 2] {
        let r = Self::area(a).inner(Margin::new(1, 1));
        Layout::horizontal([Constraint::Percentage(50); 2]).areas(Rect::new(
            r.x,
            r.bottom().saturating_sub(1),
            r.width,
            1,
        ))
    }
    pub fn draw(&self, f: &mut Frame, a: Rect) {
        let r = Self::area(a);
        if r.width < 12 || r.height < 6 {
            return;
        }
        let (title, color) = match self.kind {
            Kind::Warning => (tr("popup.warning"), Color::Yellow),
            Kind::Error => (tr("popup.error"), Color::LightRed),
            Kind::Confirm => (tr("popup.confirm"), Color::LightBlue),
        };
        let bg = Color::Rgb(37, 38, 56);
        crate::core::panel::panel(f, r, bg, color, title);
        f.render_widget(
            Paragraph::new(self.message.as_str())
                .wrap(Wrap { trim: true })
                .fg(Color::White),
            Rect::new(r.x + 2, r.y + 2, r.width - 4, r.height - 4),
        );
        let [left, right] = Self::buttons(a);
        let button = |label: &'static str, selected| {
            Paragraph::new(label)
                .centered()
                .bg(if selected { color } else { bg })
                .fg(if selected { Color::Black } else { Color::White })
                .bold()
        };
        if self.kind == Kind::Confirm {
            f.render_widget(button(tr("common.n_cancel"), !self.yes), left);
            f.render_widget(button(tr("common.y_yes"), self.yes), right)
        } else {
            f.render_widget(button("OK", true), right)
        }
    }
    pub fn event(&mut self, e: &Event, a: Rect) -> Option<bool> {
        use KeyCode::*;
        let confirm = self.kind == Kind::Confirm;
        match e {
            Event::Key(k) if k.kind == KeyEventKind::Press => match k.code {
                Esc | Backspace | Char('n' | 'N' | 'q') => Some(false),
                Char('o' | 'O' | 'y' | 'Y') if confirm => Some(true),
                Enter => Some(confirm && self.yes),
                Tab | Left | Right if confirm => {
                    self.yes = match k.code {
                        Left => false,
                        Right => true,
                        _ => !self.yes,
                    };
                    None
                }
                _ => None,
            },
            Event::Mouse(m)
                if m.kind == MouseEventKind::Down(MouseButton::Left)
                    && a.width >= 12
                    && a.height >= 6 =>
            {
                let [left, right] = Self::buttons(a);
                let p = Position::new(m.column, m.row);
                if right.contains(p) {
                    Some(confirm)
                } else if confirm && left.contains(p) {
                    Some(false)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyEvent, KeyModifiers};
    #[test]
    fn default_is_cancel() {
        let a = Rect::new(0, 1, 80, 22);
        let key = |k| Event::Key(KeyEvent::new(k, KeyModifiers::NONE));
        let mut dialog = Popup::confirm("Test");
        assert_eq!(dialog.event(&key(KeyCode::Enter), a), Some(false));
        assert_eq!(dialog.event(&key(KeyCode::Right), a), None);
        assert_eq!(dialog.event(&key(KeyCode::Enter), a), Some(true));
        assert_eq!(dialog.event(&key(KeyCode::Esc), a), Some(false))
    }
}
