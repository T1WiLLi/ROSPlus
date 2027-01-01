//! Inline reports share wrapping, scrolling and severity colours with standalone reports.
use super::*;
use crate::core::preferences::tr;
use std::time::{Duration, Instant};
const REVEAL: Duration = Duration::from_millis(160);

impl Report {
    pub fn inline(lines: Vec<String>) -> Self {
        let mut report = Self::new(if lines.is_empty() {
            vec![tr("panel.empty").into()]
        } else {
            lines
        });
        if crate::core::preferences::motion() && std::env::var_os("RSP_REDUCE_MOTION").is_none() {
            report.opening = Some(Instant::now());
        }
        report
    }
    pub fn animating(&self) -> bool {
        self.opening.is_some()
    }
    pub fn tick(&mut self) -> bool {
        let Some(start) = self.opening else {
            return false;
        };
        if start.elapsed() >= REVEAL {
            self.opening = None;
        }
        true
    }
    /// Leave space for the selected header and adjacent actions when possible.
    pub fn height(&mut self, area: Rect, count: usize) -> u16 {
        self.wrap(area.width.saturating_sub(3).max(1));
        let headers = (count.min(usize::from(area.height / 3)) as u16).max(1);
        let limit = area.height.saturating_sub(headers);
        let rows = self.wrapped.len().min(limit as usize) as u16;
        if let Some(start) = self.opening {
            let remaining = 1.0 - (start.elapsed().as_secs_f32() / REVEAL.as_secs_f32()).min(1.);
            return ((1. - remaining * remaining) * rows as f32).ceil() as u16;
        }
        rows
    }
    pub fn draw_inline(&mut self, f: &mut Frame, r: Rect) {
        if r.height == 0 || r.width < 4 {
            return;
        }
        self.wrap(r.width - 3);
        let overflow = self.wrapped.len() > r.height as usize && r.height >= 3;
        self.page = r.height as usize - usize::from(overflow);
        self.top = self.top.min(self.wrapped.len().saturating_sub(self.page));
        f.render_widget(Block::new().bg(Color::Rgb(23, 24, 38)), r);
        for y in 0..r.height {
            f.render_widget(
                Paragraph::new(if y + 1 == r.height { " ╰" } else { " │" }).fg(accent()),
                row(r, y),
            );
        }
        self.draw_rows(f, r.y, r.x + 3);
        if overflow {
            self.footer(f, Rect::new(r.x + 3, r.bottom() - 1, r.width - 3, 1))
        }
    }
}
