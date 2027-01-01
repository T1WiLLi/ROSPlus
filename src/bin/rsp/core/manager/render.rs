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
                M::subtitle(id),
                M::actions(id)
                    .iter()
                    .map(|a| {
                        Line::from(format!("  › {}", tr(a.1))).fg(match a.0 {
                            "delete" | "revoke" => PINK,
                            "key-only" | "password-only" | "either" => MINT,
                            _ => TEXT,
                        })
                    })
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
            sub = if self.repeat.is_some() {
                tr("common.repeat").into()
            } else {
                tr(M::field(a.0).unwrap_or("common.confirm_operation")).into()
            };
            let value = if a.0 == "url" || M::secret(a.0) {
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
            title = format!(
                " ◷  {}  ·  {} s",
                tr(self.operation),
                self.started.elapsed().as_secs()
            );
            sub = tr("jobs.hint").into();
        }
        self.list.draw(f, r, title, sub, lines);
        if self.pending() && !r.is_empty() {
            self.progress
                .draw(f, Rect::new(r.x, r.bottom() - 1, r.width, 1));
        }
    }
}
