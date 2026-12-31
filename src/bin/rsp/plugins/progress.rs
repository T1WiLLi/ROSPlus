//! A lightweight progress line. Call tick from poll, never block the renderer.
use crate::core::preferences::accent;
use ratatui::{
    prelude::*,
    widgets::{Gauge, Paragraph},
};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Progress {
    bytes: Option<(u64, u64)>,
    frame: usize,
    next: Option<Instant>,
}
impl Progress {
    pub fn set(&mut self, done: u64, total: u64) {
        self.bytes = (total > 0).then_some((done.min(total), total));
    }
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        if self.bytes.is_some() || self.next.is_some_and(|next| next > now) {
            return false;
        }
        self.next = Some(now + Duration::from_millis(120));
        self.frame = self.frame.wrapping_add(1);
        true
    }
    pub fn draw(&self, f: &mut Frame, r: Rect) {
        if r.is_empty() {
            return;
        }
        let area = Rect::new(r.x, r.y, r.width, 1);
        let bg = Color::Rgb(49, 50, 68);
        if let Some((done, total)) = self.bytes {
            let pct = ((u128::from(done) * 100) / u128::from(total)) as u16;
            let label = if area.width >= 28 {
                format!(
                    "{pct}%  ·  {:.2} / {:.2} MiB",
                    done as f64 / 1048576.,
                    total as f64 / 1048576.
                )
            } else {
                format!("{pct}%")
            };
            f.render_widget(
                Gauge::default()
                    .ratio(done as f64 / total as f64)
                    .gauge_style(Style::default().fg(accent()).bg(bg))
                    .label(label),
                area,
            );
        } else {
            let width = area.width as usize;
            let len = (width / 5).max(1);
            let span = (width - len).max(1);
            let start = span.abs_diff(self.frame % (2 * span));
            f.render_widget(Paragraph::new(" ".repeat(width)).bg(bg), area);
            f.render_widget(
                Paragraph::new("━".repeat(len)).fg(accent()).bg(bg),
                Rect::new(
                    area.x + start.min(width - len) as u16,
                    area.y,
                    len as u16,
                    1,
                ),
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn determinate_and_unknown_totals() {
        let mut p = Progress::default();
        p.set(5, 0);
        assert!(p.tick());
        p.set(14, 10);
        assert_eq!(p.bytes, Some((10, 10)));
        assert!(!p.tick());
        p.set(1, 4);
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(15, 1)).unwrap();
        t.draw(|f| p.draw(f, f.area())).unwrap();
        let line: String = t
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(line.contains("25%"));
    }
}
