use super::*;
impl CommandWindow {
    pub(super) fn expanded(&mut self, f: &mut Frame, r: Rect) {
        bar(f, row(r, 0), self.label());
        let body = Rect::new(r.x, r.y + 1, r.width, r.height - 2);
        let extra = match &mut self.page {
            Page::Result(v) => v.height(body, self.ops.len()),
            _ => 1,
        };
        let count = (body.height - extra) as usize;
        self.first = self
            .first
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(count))
            .min(self.ops.len().saturating_sub(count));
        for (i, item) in self.ops.iter().enumerate().skip(self.first).take(count) {
            let active = i == self.selected;
            let area = row(
                body,
                (i - self.first) as u16 + if i > self.selected { extra } else { 0 },
            );
            let icon = if active {
                "▾"
            } else if item.needs_confirmation() {
                "!"
            } else {
                "▸"
            };
            let label = format!(" {icon}  {}", item.label());
            if active {
                bar(f, area, &label);
                let content = Rect::new(area.x, area.y + 1, area.width, extra);
                match &mut self.page {
                    Page::Result(v) => v.draw_inline(f, content),
                    _ => self.progress.draw(f, content),
                }
            } else {
                let p = Paragraph::new(label).bg(if ui::hot(area, item.label()) {
                    ui::HOVER
                } else {
                    ui::CARD
                });
                f.render_widget(
                    if item.needs_confirmation() {
                        p.fg(WARN)
                    } else {
                        p
                    },
                    area,
                );
            }
            self.hits.register(area, i);
        }
        bar(
            f,
            row(r, r.height - 1),
            tr(if self.busy() {
                "jobs.hint"
            } else {
                "panel.collapse"
            }),
        );
    }
}
