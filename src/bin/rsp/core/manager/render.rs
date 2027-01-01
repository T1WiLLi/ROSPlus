use super::*;
use crate::core::ui::{self, row, CARD, SURFACE};
use ratatui::widgets::{Block, Paragraph, Wrap};
fn paint(f: &mut Frame, r: Rect, text: impl Into<String>, fg: Color, bg: Color) {
    f.render_widget(Paragraph::new(text.into()).fg(fg).bg(bg), r)
}
impl<M: Model> Manager<M> {
    fn button(&mut self, f: &mut Frame, r: Rect, text: &str, k: KeyCode) {
        self.hits.button(f, r, Hit::Key(k), text, k == Enter)
    }
    fn toolbar(&mut self, f: &mut Frame, r: Rect) {
        let mut x = r.x;
        if self.target.is_some() {
            let back = tr("panel.back");
            let n = (back.chars().count() as u16 + 2).min(r.width);
            self.button(f, Rect::new(x, r.y, n, 1), &format!(" {back}"), Esc);
            x += n;
        } else if M::extra().is_some() {
            self.button(f, Rect::new(x, r.y, 4, 1), " + ", Char('+'));
            x += 5;
        }
        let right = r.right().saturating_sub(if r.width > 42 { 16 } else { 4 });
        if x < right {
            if self.target.is_some() {
                paint(
                    f,
                    Rect::new(x, r.y, right - x, 1),
                    format!(
                        "  {}",
                        self.selected_card().map(|c| c.title.as_str()).unwrap_or("")
                    ),
                    TEXT,
                    SURFACE,
                );
            } else {
                let area = Rect::new(x, r.y, right - x, 1);
                ui::text_input(f, area, &self.query, tr("common.filter"), self.filter);
                self.hits.register(area, Hit::Key(Char('/')));
            }
        }
        let refresh = if r.width > 42 {
            format!("  ↻  {}", tr("panel.refresh"))
        } else {
            " R ".to_string()
        };
        self.button(
            f,
            Rect::new(right, r.y, r.right() - right, 1),
            &refresh,
            if self.filter { Enter } else { Char('r') },
        );
    }
    fn form(&mut self, f: &mut Frame, r: Rect, a: Action) {
        let again = self.repeat.is_some();
        let prompt = tr(if again {
            "common.repeat"
        } else {
            M::field(a.0).unwrap_or("common.confirm_operation")
        });
        ui::wizard(
            f,
            row(r, 0),
            tr(a.1),
            usize::from(again),
            if M::secret(a.0) { 3 } else { 2 },
        );
        self.hits.register(row(r, 0), Hit::Key(Esc));
        let y = (r.height / 2).max(2).min(r.height - 2);
        f.render_widget(
            Paragraph::new(prompt).wrap(Wrap { trim: true }).fg(TEXT),
            Rect::new(r.x, r.y + 1, r.width, y - 1),
        );
        let text = if a.0 == "url" || M::secret(a.0) {
            "•".repeat(self.value.chars().count().min(16))
        } else {
            self.value.clone()
        };
        ui::text_input(f, row(r, y), &text, prompt, true);
        let [cancel, ok] = ui::flex(
            row(r, r.height - 1),
            [Constraint::Fill(1), Constraint::Fill(1)],
            1,
        );
        self.button(f, cancel, tr("panel.cancel"), Esc);
        self.button(f, ok, tr("panel.submit"), Enter);
    }
    fn navigation(&mut self, f: &mut Frame, r: Rect, wide: bool) {
        let n = self.shown.len();
        let idx = if self.target.is_some() {
            self.previous
        } else {
            self.list.idx
        };
        let count = r.height as usize;
        if self.target.is_none() {
            self.list.viewport(n, count);
        }
        self.nav_top = self
            .nav_top
            .min(idx)
            .max((idx + 1).saturating_sub(count))
            .min(n.saturating_sub(count));
        f.render_widget(Block::new().bg(SURFACE), r);
        if n == 0 && !self.pending() {
            paint(f, row(r, 0), tr("panel.empty"), MUTED, SURFACE)
        }
        for (y, (pos, &i)) in self
            .shown
            .iter()
            .enumerate()
            .skip(self.nav_top)
            .take(count)
            .enumerate()
        {
            let c = &self.rows[i];
            let area = row(r, y as u16);
            let sel = pos == idx;

            let cursor = if sel { "▌" } else { " " };
            let tag = if !wide
                && c.badge.chars().count() + c.title.chars().count() + 7 <= r.width as usize
            {
                format!("  {}", c.badge)
            } else if c.badge.starts_with(['●', '○', '?']) {
                format!(" {}", c.badge.chars().next().unwrap())
            } else {
                String::new()
            };
            let space = (r.width as usize).saturating_sub(5 + tag.chars().count());
            let mut label_text = c.title.clone();
            if wide && !M::tabs(&c.id).is_empty() {
                if let Some((group, app)) = c.id.rsplit_once('/') {
                    let previous = pos
                        .checked_sub(1)
                        .and_then(|n| self.shown.get(n))
                        .and_then(|i| self.rows[*i].id.rsplit_once('/'));
                    label_text = if y > 0 && !sel && previous.is_some_and(|(g, _)| g == group) {
                        format!("  └ {app}")
                    } else {
                        format!("{group} › {app}")
                    };
                }
            }
            let short: String = if label_text.chars().count() > space && space > 1 {
                format!(
                    "{}…",
                    label_text.chars().take(space - 1).collect::<String>()
                )
            } else {
                label_text.chars().take(space).collect()
            };
            let label = Line::from(vec![
                Span::styled(
                    format!("{cursor} {} ", c.icon),
                    Style::default().fg(if sel { accent() } else { c.tone }),
                ),
                Span::styled(
                    short,
                    Style::default().fg(if sel { Color::White } else { TEXT }),
                ),
                Span::styled(tag, Style::default().fg(c.tone)),
            ]);
            ui::sidebar(f, area, label, sel, &c.title);
            self.hits.register(area, Hit::Nav(pos));
        }
    }
    fn details(&mut self, f: &mut Frame, mut r: Rect, wide: bool) {
        let Some(c) = self.selected_card() else {
            return;
        };
        let tabs = M::tabs(&c.id);
        let direct = M::direct(&c.id);
        let actions = if let Some(a) = direct {
            vec![a]
        } else {
            self.actions(&c.id)
        };
        let switches = c.switches.clone();
        let focused = self.target.is_some();
        if wide {
            let title = format!(" {}  {}", c.icon, c.title);
            let badge_width = Line::from(c.badge.as_str()).width() + 2;
            if !c.badge.is_empty()
                && Line::from(title.as_str()).width() + badge_width + 2 <= r.width as usize
            {
                let [left, tag] = ui::flex(
                    row(r, 0),
                    [Constraint::Fill(1), Constraint::Length(badge_width as u16)],
                    0,
                );
                paint(f, left, title, accent(), CARD);
                paint(f, tag, format!(" {}", c.badge), SURFACE, c.tone);
                paint(f, row(r, 1), "", TEXT, CARD);
            } else {
                paint(f, row(r, 0), title, accent(), CARD);
                paint(f, row(r, 1), format!(" {}", c.badge), c.tone, CARD);
            }
            let text = if c.detail.is_empty() {
                M::subtitle(&c.id)
            } else {
                c.detail.clone()
            };
            f.render_widget(
                Paragraph::new(text)
                    .wrap(Wrap { trim: true })
                    .fg(MUTED)
                    .bg(CARD),
                Rect::new(r.x, r.y + 2, r.width, 2),
            );
            if focused && !tabs.is_empty() {
                let items: Vec<_> = tabs
                    .iter()
                    .enumerate()
                    .map(|(i, label)| (Hit::Key(Char((b'1' + i as u8) as char)), tr(label)))
                    .collect();
                self.hits.tabs(f, row(r, 4), &items, self.section)
            } else {
                paint(
                    f,
                    row(r, 4),
                    format!(" {}  ─────  {}", tr("panel.actions"), actions.len()),
                    if focused { accent() } else { MUTED },
                    BG,
                );
            }
            r.y += 5;
            r.height -= 5;
        } else {
            if focused && !tabs.is_empty() {
                let items: Vec<_> = tabs
                    .iter()
                    .enumerate()
                    .map(|(i, label)| (Hit::Key(Char((b'1' + i as u8) as char)), tr(label)))
                    .collect();
                self.hits
                    .tabs(f, Rect::new(r.x, r.y - 1, r.width, 1), &items, self.section)
            } else {
                paint(
                    f,
                    Rect::new(r.x, r.y - 1, r.width, 1),
                    format!(" {}  {}", c.badge, c.detail),
                    c.tone,
                    SURFACE,
                );
            }
        }
        let expanded = self.report.is_some();
        if expanded && r.height == 1 {
            r.height += 1;
        }
        let extra = self
            .report
            .as_mut()
            .map_or(0, |v| v.height(r, actions.len()));
        let cols = if !expanded
            && actions.len() >= 3
            && r.width >= 48
            && actions
                .iter()
                .all(|a| Line::from(tr(a.1)).width() + 6 <= r.width as usize / 2)
        {
            2
        } else {
            1
        };
        self.columns = cols;
        let stride = if !expanded && r.height as usize >= actions.len().div_ceil(cols) * 2 {
            2
        } else {
            1
        };
        let page = (((r.height - extra) as usize / stride) * cols).max(1);
        if focused {
            self.list.viewport(actions.len(), page);
        }
        let top = if focused && self.list.idx >= page {
            (self.list.idx / cols + 1) * cols - page
        } else {
            0
        };
        for (n, (i, action)) in actions.iter().enumerate().skip(top).take(page).enumerate() {
            let active = focused && i == self.list.idx;
            let danger = matches!(
                action.0,
                "delete"
                    | "web-on"
                    | "revoke"
                    | "remove"
                    | "peer-remove"
                    | "guard-off"
                    | "vpn-off"
                    | "firewall-off"
                    | "public"
            );
            let fg = if danger {
                PINK
            } else if active {
                accent()
            } else {
                TEXT
            };
            let prefix = if active && expanded {
                "▾"
            } else if !M::mutable(action.0) {
                "▸"
            } else if danger {
                "!"
            } else if M::field(action.0).is_some() {
                "✎"
            } else {
                "◆"
            };
            let track = row(
                r,
                ((n / cols) * stride) as u16 + if i > self.list.idx { extra } else { 0 },
            );
            let area = if cols == 2 {
                ui::flex(track, [Constraint::Fill(1); 2], 1)[n % 2]
            } else {
                track
            };
            let hover = ui::hot(area, tr(action.1));
            let bg = if hover {
                ui::HOVER
            } else if active {
                BAR
            } else {
                CARD
            };
            let lead = if active { "▌" } else { " " };
            paint(f, area, format!("{lead}{prefix}  {}", tr(action.1)), fg, bg);
            if let Some(&(_, on)) = switches.iter().find(|(verb, _)| *verb == action.0) {
                let w = if Line::from(tr(action.1)).width() + 15 <= area.width as usize {
                    11
                } else {
                    4
                };
                if area.width >= 18
                    && Line::from(tr(action.1)).width() + 4 + w as usize <= area.width as usize
                {
                    ui::toggle_switch(
                        f,
                        Rect::new(area.right() - w, area.y, w, 1),
                        on,
                        active || hover,
                    );
                }
            }
            self.hits.register(area, Hit::Action(i));
            if active {
                if let Some(report) = &mut self.report {
                    report.draw_inline(f, Rect::new(r.x, area.y + 1, r.width, extra));
                }
            }
        }
    }
    pub(super) fn render(&mut self, f: &mut Frame, r: Rect, _: &Status) {
        self.hits.clear();
        self.columns = 1;
        if self.action.is_some() || r.width < 68 || r.height < 10 {
            self.split.reset()
        }
        if r.height < 4 || r.width < 12 {
            return;
        }

        f.render_widget(Block::new().bg(BG), r);
        if let Some(a) = self.action.clone() {
            self.form(f, r, a);
            return;
        }
        self.toolbar(f, row(r, 0));
        let wide = r.width >= 68 && r.height >= 10;
        let body = Rect::new(r.x, r.y + 2, r.width, r.height - 3);
        let focused = self.target.is_some();
        let mut hint = if focused {
            tr("panel.choose")
        } else {
            tr("panel.navigate")
        };
        if self.filter {
            hint = tr("panel.submit")
        }
        if !self.list.notice.is_empty() {
            hint = &self.list.notice;
        }
        if self.report.is_some() {
            hint = tr("panel.collapse");
        }
        paint(f, row(r, r.height - 1), format!(" {hint}"), MUTED, SURFACE);
        if wide {
            let (nav, right) = self.split.draw(f, body);
            paint(
                f,
                row(r, 1),
                format!(" {}   ·   {}", tr(M::TITLE), self.shown.len()),
                MUTED,
                BG,
            );
            self.navigation(f, nav, true);
            self.details(f, right, true);
            if self.columns == 2 && focused && self.list.notice.is_empty() && !self.busy() {
                paint(f, row(r, r.height - 1), tr("ui.grid"), MUTED, SURFACE);
            }
        } else if focused {
            self.details(f, body, false)
        } else {
            paint(f, row(r, 1), format!(" {}", tr(M::TITLE)), MUTED, BG);
            self.navigation(f, body, false)
        }
        if self.rows.is_empty() && !self.pending() && wide {
            paint(f, row(r, 2), tr(M::HEADER), MUTED, SURFACE);
            paint(f, row(r, 3), tr("panel.empty"), TEXT, SURFACE);
        }
        if self.busy() {
            if self.rows.is_empty() {
                ui::skeleton(f, body)
            }
            let secs = self.started.elapsed().as_secs();
            paint(
                f,
                row(r, 0),
                format!(" ◷  {secs}s  ·  {}", tr(self.operation)),
                accent(),
                BAR,
            );
            paint(f, row(r, 1), tr("jobs.hint"), MUTED, SURFACE);
            self.progress.draw(f, row(r, r.height - 1));
        }
    }
}
