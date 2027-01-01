use super::*;
use crate::core::ui;
use ratatui::widgets::{Paragraph, Wrap};
const MUTED: Color = Color::Rgb(177, 183, 210);
const GREEN: Color = Color::Rgb(166, 227, 161);
const WARN: Color = Color::Rgb(250, 205, 135);

impl Updates {
    pub(super) fn actions(&self) -> &'static [usize] {
        match self.state {
            State::AdvancedOnly => &[0, 1],
            State::Available(_) | State::Ready(_) | State::Pending | State::Reload => &[0, 1, 2],
            _ => &[0, 2],
        }
    }
    fn labels(&self) -> (Color, String, String, &'static str) {
        let values = match &self.state {
            State::Checking => (accent(), self.phase, "upgrade.wait", ""),
            State::Current => (
                GREEN,
                "release.current",
                "upgrade.latest",
                "upgrade.refresh",
            ),
            State::Done => (GREEN, "upgrade.done", "upgrade.latest", "upgrade.refresh"),
            State::AdvancedOnly => (
                WARN,
                "upgrade.manual",
                "upgrade.manual_hint",
                "upgrade.advanced",
            ),
            State::Reload => (
                WARN,
                "upgrade.restart",
                "upgrade.reload_hint",
                "upgrade.reload",
            ),
            State::Pending => (WARN, "upgrade.pending", "upgrade.timer", "upgrade.keep"),
            State::Available(r) => {
                return (
                    accent(),
                    format!("{}  {}", tr("release.available"), r.tag_name),
                    format!(
                        "{:.2} MiB  ·  {}",
                        r.size() as f64 / 1048576.,
                        tr("upgrade.auto")
                    ),
                    tr("upgrade.install"),
                )
            }
            State::Ready(v) => {
                return (
                    GREEN,
                    format!("{}  v{v}", tr("release.ready")),
                    tr("upgrade.auto").into(),
                    tr("upgrade.install"),
                )
            }
            State::Error(msg) => {
                return (
                    Color::LightRed,
                    tr("upgrade.failed").into(),
                    msg.clone(),
                    tr("upgrade.retry"),
                )
            }
        };
        (
            values.0,
            tr(values.1).into(),
            tr(values.2).into(),
            tr(values.3),
        )
    }
    pub(super) fn render(&mut self, f: &mut Frame, r: Rect, s: &Status) {
        self.buttons.clear();
        if let Some(v) = &mut self.advanced {
            v.draw(f, r, s);
            if v.at_menu() {
                f.render_widget(
                    Paragraph::new(tr("upgrade.back")).fg(accent()).bold(),
                    Rect::new(r.x, r.y, r.width, 1),
                )
            }
            return;
        }

        if r.width < 4 || r.height < 4 {
            return;
        }
        let row = |n: u16| Rect::new(r.x + 1, r.y + n, r.width - 2, 1);
        let (color, title, hint, primary) = self.labels();
        if let Some(report) = &mut self.report {
            f.render_widget(Paragraph::new(title).bold().fg(color), row(0));
            f.render_widget(
                Paragraph::new(format!(" ▾  {}", tr("release.notes")))
                    .fg(accent())
                    .bold(),
                row(1),
            );
            self.buttons.register(row(1), 1);
            let area = Rect::new(r.x + 1, r.y + 2, r.width - 2, r.height - 2);
            let height = report.height(area, 1);
            report.draw_inline(f, Rect { height, ..area });
            f.render_widget(
                Paragraph::new(tr("panel.collapse")).fg(MUTED),
                row(r.height - 1),
            );
            return;
        }
        let wide = r.height >= 9 && r.width >= 32;
        let count = self.actions().len() as u16;
        let spread = wide && self.job.is_none() && r.height >= 11;
        let top = r.height - count * if spread { 2 } else { 1 };
        if wide {
            let head = Rect::new(r.x + 1, r.y, r.width - 2, 1);
            let [brand, version] = ui::flex(head, [Constraint::Fill(1), Constraint::Length(15)], 0);
            f.render_widget(
                Paragraph::new(format!(" ◈  ROSPlus   ·   {}", tr("upgrade.installed")))
                    .fg(crate::core::preferences::TEXT)
                    .bg(ui::CARD)
                    .bold(),
                brand,
            );
            f.render_widget(
                Paragraph::new(format!("v{} ", env!("CARGO_PKG_VERSION")))
                    .right_aligned()
                    .fg(accent())
                    .bg(ui::CARD),
                version,
            );
        }
        let y = if wide { 2 } else { 0 };
        let icon = match self.state {
            State::Error(_) => "!",
            State::Done | State::Current => "✓",
            State::Pending => "◷",
            _ => "⇩",
        };
        f.render_widget(
            Paragraph::new(format!("{icon}  {title}")).bold().fg(color),
            row(y),
        );
        if self.job.is_some() {
            self.progress.draw(f, row(y + 1));
            f.render_widget(
                Paragraph::new(hint).wrap(Wrap { trim: true }).fg(MUTED),
                Rect::new(r.x + 1, r.y + y + 2, r.width - 2, r.height - y - 2),
            );
            return;
        }
        if top > y + 1 {
            f.render_widget(
                Paragraph::new(hint).wrap(Wrap { trim: true }).fg(MUTED),
                Rect::new(r.x + 1, r.y + y + 1, r.width - 2, top - y - 1),
            );
        }
        for (j, &index) in self.actions().iter().enumerate() {
            let label = match index {
                0 => primary,
                1 if matches!(self.state, State::Available(_)) => tr("release.notes"),
                1 => tr("upgrade.refresh"),
                _ => tr("upgrade.advanced"),
            };
            let rect = row(top + j as u16 * if spread { 2 } else { 1 });
            self.buttons
                .button(f, rect, index, label, self.selected == index);
        }
    }
}
