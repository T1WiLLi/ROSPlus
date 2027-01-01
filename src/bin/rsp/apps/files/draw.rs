use super::*;
use crate::core::ui;
use ratatui::widgets::{Block, Borders, Paragraph};
impl Files {
    pub(super) fn panels(&self, r: Rect) -> (Rect, Rect) {
        let side = if !self.options.hide_sidebar && r.width >= 56 {
            16
        } else {
            0
        };
        (
            Rect::new(r.x, r.y + 1, side, r.height - 1),
            Rect::new(r.x + side, r.y + 1, r.width - side, r.height - 1),
        )
    }
}
fn line(f: &mut Frame, r: Rect, s: &str, fg: Color, bg: Color) {
    f.render_widget(Paragraph::new(s).fg(fg).bg(bg), r);
}
impl Files {
    pub(super) fn render(&mut self, f: &mut Frame, r: Rect) {
        self.headers.clear();
        if r.width < 12 || r.height < 4 {
            return;
        }
        if let Some((name, report)) = &mut self.report {
            report.draw(f, r, &format!(" ‹ {name}"), tr("common.back"));
            return;
        }
        if r.height < 5 {
            return;
        }
        let (side, main) = self.panels(r);
        let start = if r.width >= 24 { 15 } else { 12 };
        for (i, (symbol, enabled)) in [
            (" ‹ ", !self.back.is_empty()),
            (" › ", !self.forward.is_empty()),
            (" ↑ ", self.path.parent().is_some()),
            (" ↻ ", true),
            (" ★ ", true),
        ]
        .into_iter()
        .take(start / 3)
        .enumerate()
        {
            let area = Rect::new(r.x + i as u16 * 3, r.y, 3, 1);
            ui::button(f, area, symbol, i == 4 && self.pinned(), enabled);
            ui::hot(
                area,
                tr([
                    "ui.previous",
                    "ui.next",
                    "ui.parent",
                    "files.refresh",
                    "files.pinned",
                ][i]),
            );
        }
        let start = start as u16;
        ui::button(
            f,
            Rect::new(r.right() - 3, r.y, 3, 1),
            "≡",
            self.menu.is_some(),
            true,
        );
        let edit = self.mode == Mode::Address;
        let path = if edit {
            format!("{}▏", self.address)
        } else if self.pinned() {
            tr("files.pinned").into()
        } else {
            safe(&self.path.to_string_lossy())
        };
        ui::text_input(
            f,
            Rect::new(r.x + start, r.y, r.width.saturating_sub(start + 3), 1),
            path.trim_end_matches('▏'),
            "/",
            edit,
        );
        if side.width > 0 {
            f.render_widget(
                Block::default()
                    .bg(BG)
                    .borders(Borders::RIGHT)
                    .border_style(Style::new().fg(BAR)),
                side,
            );
            for (i, (label, path)) in self
                .places
                .iter()
                .take(side.height.saturating_sub(1) as usize)
                .enumerate()
            {
                let selected = *path == self.path;
                let label = format!(" {} {}", ["⌂", "★", "/", "⚙", "≡", "◷", "▰"][i], tr(label));
                ui::sidebar(
                    f,
                    Rect::new(side.x, side.y + 1 + i as u16, side.width - 1, 1),
                    Line::from(label.clone()).fg(if selected { accent() } else { TEXT }),
                    selected,
                    &label,
                )
            }
        }
        let title = if self.mode == Mode::Filter || !self.query.is_empty() {
            format!(
                " / {}{}",
                self.query,
                if self.mode == Mode::Filter { "▏" } else { "" }
            )
        } else {
            format!(" / {}", tr("files.filter"))
        };
        let width = main.width as usize;
        let dates = width >= 47;
        let names = width.saturating_sub(if dates { 24 } else { 11 });
        let heading = format!(
            " {:<n$}{}{:>10}",
            format!(
                "{} {}",
                tr("files.name"),
                if self.options.sort_size { " " } else { "↑" }
            ),
            if dates { "UTC          " } else { "" },
            format!(
                "{} {}",
                tr("files.size"),
                if self.options.sort_size { "↓" } else { " " }
            ),
            n = names.saturating_sub(1)
        );
        let pinned = self.pinned();
        let lines = self.shown.iter().map(|&i| {
            let e = &self.files[i];
            let mut name = String::new();
            let mut used = 0;
            for c in e.name.chars() {
                let w = Span::raw(c.to_string()).width();
                if used + w > names.saturating_sub(3) {
                    break;
                }
                used += w;
                name.push(c)
            }
            let prefix = if !pinned && self.pins.contains(&e.path) {
                "★"
            } else if e.dir {
                "▸"
            } else if e.regular {
                "·"
            } else {
                "×"
            };
            let mut spans = vec![format!(
                " {prefix} {name}{}",
                " ".repeat(names.saturating_sub(used + 3))
            )
            .fg(if e.dir { accent() } else { TEXT })];
            if dates {
                spans.push(format!("{:<13}", e.modified).fg(MUTED))
            }
            if e.regular {
                spans.push(format!("{:>10}", crate::core::list::size(e.size)).fg(MINT))
            }
            Line::from(spans)
        });
        let show_hint = self.list.notice.is_empty();
        if show_hint {
            let current = if self.shown.is_empty() {
                0
            } else {
                self.list.idx + 1
            };
            let hint = if main.width >= 36 {
                tr("files.hint")
            } else {
                "O · ≡"
            };
            self.list.notice = format!("▲ {current}/{} ▼  {hint}", self.shown.len());
        }
        self.list.draw_rows(f, main, title, heading, lines);
        if main.width >= 25 {
            let head = ui::row(main, 1);
            let [a, _, b] = ui::flex(
                head,
                [
                    Constraint::Fill(1),
                    Constraint::Length(if dates { 13 } else { 0 }),
                    Constraint::Length(11),
                ],
                0,
            );
            self.headers.sort_header(
                f,
                head,
                &[
                    (false, a, tr("files.name"), false),
                    (true, b, tr("files.size"), true),
                ],
                self.options.sort_size,
            );
        }
        if self.shown.is_empty() && pinned && self.query.is_empty() {
            let row = Rect::new(main.x, main.y + 2, main.width, 1);
            f.render_widget(ratatui::widgets::Clear, row);
            line(f, row, tr("files.empty_pins"), MUTED, BG);
        }
        if show_hint {
            self.list.notice.clear();
        }
        if main.width >= 30 && !self.pinned() {
            let label = format!(
                "{} {}",
                if self.options.hidden { "✓" } else { "○" },
                tr("files.hidden")
            );
            line(
                f,
                Rect::new(main.right() - 14, main.y, 14, 1),
                &format!("{label:<14}"),
                if self.options.hidden { MINT } else { MUTED },
                BAR,
            );
        }
        if let Some(menu) = &mut self.menu {
            menu.draw(f, r)
        }
    }
}
