use super::*;
use crate::core::ui;
pub(super) fn columns(a: Rect) -> usize {
    (a.width.saturating_sub(4) / 17).clamp(2, 5) as usize
}
impl Desk {
    pub(super) fn launcher(&mut self, f: &mut Frame, a: Rect) {
        let cols = columns(a);
        let tall = a.height >= 21;
        let step = if tall { 5 } else { 2 };
        let rows = APPS
            .len()
            .div_ceil(cols)
            .min((a.height.saturating_sub(5) as usize / step).max(1));
        let w = (cols * 17 + 4) as u16;
        let h = (rows * step + 5) as u16;
        if a.width < w || a.height < h {
            return;
        }
        let r = Rect::new(a.x + (a.width - w) / 2, a.y + (a.height - h) / 2, w, h);
        let accent = apps::accent();
        crate::core::panel::panel(f, r, FACE, accent, tr("common.applications"));
        let results = self.matches();
        let first = (self.selected / cols + 1).saturating_sub(rows) * cols;
        let [field, count] = ui::flex(
            ui::row(inner(r), 0),
            [Constraint::Fill(1), Constraint::Length(10)],
            1,
        );
        let content = if self.query.is_empty() {
            format!(" ⌕  {} …", tr("ui.launcher"))
        } else {
            format!(" ⌕  {}▏", self.query)
        };
        f.render_widget(Paragraph::new(content).fg(TEXT).bg(ui::SURFACE), field);
        center(
            f,
            count,
            &format!(
                "{} / {}",
                usize::from(!results.is_empty()) + self.selected,
                results.len()
            ),
            accent,
        );
        if results.is_empty() {
            center(f, ui::row(inner(r), 3), tr("common.no_results"), DIM)
        }
        for (n, &index) in results.iter().skip(first).take(cols * rows).enumerate() {
            let rect = Rect::new(
                r.x + 2 + (n % cols * 17) as u16,
                r.y + 3 + (n / cols * step) as u16,
                16,
                (step - 1) as u16,
            );
            let sel = n + first == self.selected;
            let hover = self.hot(rect);
            let running = self.wins.iter().any(|v| v.kind == index);
            let app = &APPS[index];
            let color = if hover { Color::White } else { app.color };
            fill(
                f,
                rect,
                if hover {
                    ui::HOVER
                } else if sel {
                    HI
                } else {
                    ui::CARD
                },
            );
            if tall {
                for (line, icon) in app.icon.iter().enumerate() {
                    center(f, ui::row(rect, line as u16), icon, color);
                }
                center(
                    f,
                    ui::row(rect, 3),
                    name(index),
                    if sel { accent } else { TEXT },
                );
                if running {
                    text(f, rect.right() - 2, rect.y, "●", fg(GREEN))
                }
            } else {
                let mark = if running { "●" } else { app.sign };
                center(f, rect, &format!("{mark} {}", name(index)), color)
            }
            if sel {
                text(f, rect.x, rect.y, "▌", fg(accent))
            }
            self.buttons.push((rect, Cmd::Open(index)));
        }
        let note = format!(
            "← ↑ ↓ →    ↵ {}     Esc {}",
            tr("ui.open"),
            tr("common.cancel")
        );
        center(f, ui::row(r, h - 2), &note, DIM)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_app_has_a_visible_launch_target_after_keyboard_navigation() {
        let mut d = Desk::default();
        let s = Status::default();
        for (w, h) in [(54, 15), (80, 24), (140, 40)] {
            let a = Rect::new(0, 0, w, h);
            let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            d.command(Cmd::Search, a);
            for i in 0..APPS.len() {
                d.buttons.clear();
                t.draw(|f| d.launcher(f, a)).unwrap();
                assert!(d
                    .buttons
                    .iter()
                    .any(|(r, c)| *c == Cmd::Open(i) && r.intersection(a) == *r));
                d.key(Tab.into(), a, &s);
            }
        }
    }
}
