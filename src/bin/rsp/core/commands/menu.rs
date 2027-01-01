use super::*;
use crate::core::preferences::{MUTED, TEXT};
#[derive(Default)]
pub(super) struct Filter {
    source: Vec<String>,
    query: String,
    pub editing: bool,
}
impl Filter {
    pub fn load(&mut self, lines: Vec<String>) -> Report {
        self.source = lines;
        self.results()
    }
    fn results(&self) -> Report {
        let query = self.query.to_lowercase();
        let rows: Vec<_> = self
            .source
            .iter()
            .filter(|s| query.is_empty() || s.to_lowercase().contains(&query))
            .cloned()
            .collect();
        Report::new(if rows.is_empty() {
            vec![tr("panel.empty").into()]
        } else {
            rows
        })
    }
    pub fn input(&mut self, key: KeyCode, report: &mut Report) -> bool {
        use KeyCode::*;
        match key {
            Char('/') if !self.editing => {
                self.editing = true;
                return true;
            }
            Esc => {
                self.editing = false;
                self.query.clear()
            }
            Enter if self.editing => {
                self.editing = false;
                return true;
            }
            Backspace if self.editing => {
                self.query.pop();
            }
            Char(c) if self.editing => {
                if !c.is_control() && self.query.len() < 128 {
                    self.query.push(c)
                }
            }
            _ => return false,
        }
        *report = self.results();
        true
    }
    pub fn draw(&self, f: &mut Frame, r: Rect) {
        let width = r.width.saturating_sub(12);
        let [search, reload] = ui::flex(r, [Constraint::Length(width), Constraint::Fill(1)], 0);
        ui::text_input(f, search, &self.query, tr("common.filter"), self.editing);
        ui::button(f, reload, tr("panel.refresh"), false, true);
    }
}
impl CommandWindow {
    pub(super) fn draw_menu(&mut self, f: &mut Frame, r: Rect) {
        let step = stride(self.ops, r);
        let page = (r.height as usize - 3) / step;
        self.first = self
            .first
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(page))
            .min(self.ops.len().saturating_sub(page));
        bar(f, row(r, 0), self.label());
        f.render_widget(Paragraph::new(tr("common.enter_open")).fg(MUTED), row(r, 1));
        for (n, (i, item)) in self
            .ops
            .iter()
            .enumerate()
            .skip(self.first)
            .take(page)
            .enumerate()
        {
            let area = Rect::new(r.x, r.y + 2 + (n * step) as u16, r.width, step as u16);
            let (icon, desc) = match item {
                Operation::Doctor => ("◉", "tools.doctor"),
                Operation::Logs => ("≡", "tools.logs"),
                Operation::Repair => ("✚", "tools.repair"),
                Operation::Reboot => ("↻", "tools.reboot"),
                Operation::Poweroff => ("⏻", "tools.off"),
                _ if item.needs_confirmation() => ("!", "panel.warning"),
                _ => ("▸", "panel.only"),
            };
            let sel = i == self.selected;
            let bg = if ui::hot(area, tr(desc)) {
                ui::HOVER
            } else if sel {
                BAR
            } else if i % 2 == 0 {
                ui::CARD
            } else {
                ui::SURFACE
            };
            let fg = if item.needs_confirmation() {
                WARN
            } else if sel {
                accent()
            } else {
                TEXT
            };
            let lead = if sel { "▌" } else { " " };
            let mut line = vec![Line::from(format!("{lead} {icon}   {}", item.label()))
                .fg(fg)
                .bold()];
            if step == 2 {
                line.push(Line::from(format!("      {}", tr(desc))).fg(MUTED))
            }
            f.render_widget(Paragraph::new(line).bg(bg), area);
            self.hits.register(area, i);
        }
        let message = tr(if self.active().needs_confirmation() {
            "panel.warning"
        } else {
            "panel.only"
        });
        bar(
            f,
            row(r, r.height - 1),
            &format!(
                " {} / {}   ·   {message}",
                self.selected + 1,
                self.ops.len()
            ),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_does_not_interpret_shortcut_letters() {
        let mut filter = Filter::default();
        let mut v = filter.load(vec!["Ready".into(), "Offline".into()]);
        assert!(filter.input(KeyCode::Char('/'), &mut v));
        assert!(filter.input(KeyCode::Char('r'), &mut v));
        assert_eq!(v.dimensions().1, 6);
        assert!(filter.input(KeyCode::Esc, &mut v));
        assert_eq!(v.dimensions().1, 7);
    }
}
