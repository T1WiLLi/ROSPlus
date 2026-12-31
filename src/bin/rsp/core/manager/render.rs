use super::*;
impl<M: Model> Manager<M> {
    pub(super) fn render(&mut self, f: &mut Frame, r: Rect, _: &Status) {
        if let Some(report) = &mut self.report {
            report.draw(f, r, &format!(" ‹ {}", tr(M::TITLE)), tr("common.back"));
            return;
        }
        let (mut title, mut sub, mut lines) = if let Some(id) = &self.target {
            (
                format!(" ‹ {id}"),
                tr("common.back").into(),
                M::actions(id)
                    .iter()
                    .map(|a| Line::from(format!("  › {}", tr(a.1))))
                    .collect(),
            )
        } else {
            let extra = if M::extra().is_some() { "[+]  " } else { "" };
            (
                format!(
                    " [r] {extra}/ {}{}",
                    if !self.filter && self.query.is_empty() {
                        tr("common.filter")
                    } else {
                        &self.query
                    },
                    if self.filter { "▏" } else { "" }
                ),
                tr(M::HEADER).to_owned(),
                self.shown
                    .iter()
                    .map(|&i| {
                        let row = &self.rows[i];
                        Line::from(row.1.clone()).fg(row.2)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        if let Some(a) = &self.action {
            title = format!(" ‹ {}", tr(a.1));
            sub = tr(M::field(a.0).unwrap_or("common.confirm_operation")).into();
            let value = if a.0 == "url" {
                "•".repeat(self.value.len().min(16))
            } else {
                self.value.clone()
            };
            lines = vec![
                Line::from(format!(" {value}▏")).fg(MINT),
                Line::from(" Esc   ·   Enter ↵"),
            ];
        }
        if self.pending() {
            title = " …".into()
        }
        self.list.draw(f, r, title, sub, lines)
    }
}
