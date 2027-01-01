use super::*;
use ratatui::widgets::Block;
fn values(p: &Preferences) -> Vec<(&'static str, String)> {
    vec![
        (
            "Accent",
            [
                tr("common.lavender"),
                tr("common.mint"),
                tr("common.pink"),
                "Cyan",
            ][p.theme]
                .to_owned(),
        ),
        (tr("common.language"), tr("language.name").into()),
        (
            tr("common.time_zone"),
            p.offset
                .map(|v| format!("UTC{v:+}"))
                .unwrap_or_else(|| tr("common.system").into()),
        ),
        (
            tr("common.taskbar"),
            [
                tr("common.bottom"),
                tr("common.top"),
                tr("common.left"),
                tr("common.right"),
            ][p.bar as usize]
                .into(),
        ),
        (tr("common.wallpaper"), toggle(wallpaper())),
        (
            tr("common.border"),
            if colored_border() {
                tr("common.theme")
            } else {
                tr("common.white")
            }
            .into(),
        ),
        ("Widgets", toggle(widgets())),
        ("RAM", if p.ram_percent { "%" } else { "Mo" }.into()),
        (
            tr("common.storage"),
            if p.disk_percent { "%" } else { "Go" }.into(),
        ),
        (
            tr("common.disk"),
            if p.disk_used {
                tr("common.used")
            } else {
                tr("common.free")
            }
            .into(),
        ),
        (tr("common.snap_alt"), toggle(snap())),
        (
            tr("common.icons"),
            if compact() {
                tr("common.compact")
            } else {
                tr("common.large")
            }
            .into(),
        ),
        (tr("common.hints"), toggle(hints())),
        ("URL image", tr("common.paste_https_link").into()),
        (
            tr("common.quality"),
            format!(
                "{} / {MAX_QUALITY}  ·  {}",
                quality(),
                match quality() {
                    8..=10 if !graphics() => tr("common.quality_fallback"),
                    8 => "854×480 · SIXEL",
                    9 => "1024×576 · SIXEL",
                    10 => "1280×720 · SIXEL",
                    _ => tr("common.quality_range"),
                }
            ),
        ),
        (
            tr("common.source"),
            match source() {
                Wallpaper::Custom => tr("wallpaper.custom"),
                Wallpaper::Banner => tr("wallpaper.default"),
                Wallpaper::Mountains => tr("common.mountains"),
            }
            .into(),
        ),
        (tr("common.layout"), tr("common.reset").into()),
        (
            tr("app.files"),
            if p.files.start_pinned {
                tr("files.pinned")
            } else {
                tr("files.home")
            }
            .into(),
        ),
        (tr("files.dotfiles"), toggle(p.files.hidden)),
        (
            tr("files.sort"),
            if p.files.sort_size {
                tr("files.size")
            } else {
                tr("files.name")
            }
            .into(),
        ),
        (tr("files.sidebar"), toggle(!p.files.hide_sidebar)),
        (tr("ui.motion"), toggle(!p.reduce_motion)),
    ]
}
impl Settings {
    pub(super) fn id(&self) -> usize {
        GROUPS[self.group][self.list.idx]
    }
    pub(super) fn category(&mut self, index: usize) {
        self.group = index;
        self.list = ListState::default();
        self.list.viewport(GROUPS[index].len(), 1)
    }
    pub(super) fn activate(&mut self) {
        let p = preferences();
        let current = match self.id() {
            0 => p.theme,
            3 => p.bar as usize,
            _ => return self.change(true),
        };
        self.dropdown = Some(ContextMenu::new(self.anchor, 4, current))
    }
    pub(super) fn pick(&mut self, result: Choice) {
        match result {
            Choice::Wait => return,
            Choice::Dismiss => {}
            Choice::Pick(i) => {
                let mut p = preferences();
                if self.id() == 0 {
                    p.theme = i
                } else {
                    p.bar = i as u8
                }
                self.store(p)
            }
        }
        self.dropdown = None
    }
    pub(super) fn render(&mut self, f: &mut Frame, r: Rect) {
        self.hits.clear();
        if r.width < 10 || r.height < 4 {
            return;
        }
        let [head, body, foot] = ui::column(
            r,
            [
                Constraint::Length(1),
                Constraint::Fill(1),
                Constraint::Length(1),
            ],
            0,
        );
        if self.editing {
            ui::wizard(f, head, tr("common.wallpaper"), 0, 2);
            f.render_widget(
                Paragraph::new(" HTTPS · PNG / JPEG / WebP · 8 MiB").fg(MUTED),
                ui::row(body, 0),
            );
            ui::text_input(
                f,
                ui::row(body, body.height / 2),
                &self.query,
                "https://",
                true,
            );
            let [a, b] = ui::flex(foot, [Constraint::Fill(1); 2], 1);
            self.hits
                .button(f, a, Hit::Key(KeyCode::Esc), tr("common.cancel"), false);
            self.hits
                .button(f, b, Hit::Key(KeyCode::Enter), tr("panel.submit"), true);
            return;
        }
        let categories = [
            tr("ui.appearance"),
            tr("ui.desktop"),
            tr("common.wallpaper"),
            "Widgets",
            tr("app.files"),
        ];
        let icons = ["◈", "▣", "◩", "▥", "▰"];
        let wide = r.width >= 55 && r.height >= 11;
        let pane = if wide {
            let [side, pane] = ui::flex(body, [Constraint::Length(18), Constraint::Fill(1)], 1);
            f.render_widget(Block::new().bg(ui::SURFACE), side);
            f.render_widget(
                Paragraph::new(format!(
                    " ⚙  {}   /   {}",
                    tr("common.preferences"),
                    categories[self.group]
                ))
                .bold()
                .fg(accent())
                .bg(BAR),
                head,
            );
            for (i, label) in categories.iter().enumerate() {
                let area = ui::row(
                    side,
                    if body.height >= 11 {
                        1 + i as u16 * 2
                    } else {
                        i as u16 + 1
                    },
                );
                let sel = self.group == i;
                ui::sidebar(
                    f,
                    area,
                    Line::from(format!(" {}  {label}", icons[i])).fg(if sel {
                        accent()
                    } else {
                        TEXT
                    }),
                    sel,
                    label,
                );
                self.hits.register(area, Hit::Category(i));
            }
            pane
        } else {
            self.hits.tabs(
                f,
                head,
                &std::array::from_fn::<_, 5, _>(|i| {
                    (
                        Hit::Category(i),
                        if r.width >= 50 {
                            categories[i]
                        } else {
                            icons[i]
                        },
                    )
                }),
                self.group,
            );
            body
        };
        let p = preferences();
        let data = values(&p);
        let group = GROUPS[self.group];
        let step = if pane.height as usize >= group.len() * 2 + 1 {
            2
        } else {
            1
        };
        let page = pane.height as usize / step;
        self.list.viewport(group.len(), page);
        for (n, (i, &id)) in group
            .iter()
            .enumerate()
            .skip(self.list.top)
            .take(page)
            .enumerate()
        {
            let area = ui::row(pane, (n * step + step - 1) as u16);
            let selected = i == self.list.idx;
            let (label, value) = &data[id];
            let hovered = ui::hot(area, &format!("{label} · {value}"));
            let bg = if hovered {
                ui::HOVER
            } else if selected {
                BAR
            } else {
                ui::CARD
            };
            let [left, right] =
                ui::flex(area, [Constraint::Percentage(44), Constraint::Fill(1)], 0);
            f.render_widget(
                Paragraph::new(format!("{} {label}", if selected { "▌" } else { " " }))
                    .fg(if selected { accent() } else { TEXT })
                    .bg(bg),
                left,
            );
            self.hits.register(area, Hit::Value(i, false));
            if selected {
                self.anchor = right
            }
            if matches!(id, 4 | 6 | 10 | 12 | 18 | 20 | 21) {
                ui::toggle_switch(f, right, value == &toggle(true), selected || hovered)
            } else if id == 0 {
                f.render_widget(
                    Paragraph::new(Line::from(
                        THEMES
                            .iter()
                            .enumerate()
                            .map(|(i, &c)| {
                                if p.theme == i {
                                    " ◉".fg(c)
                                } else {
                                    " ●".fg(c)
                                }
                            })
                            .chain(std::iter::once(format!("  {value} ▾").fg(TEXT)))
                            .collect::<Vec<_>>(),
                    ))
                    .bg(bg),
                    right,
                )
            } else {
                let text = match id {
                    3 => format!(" {value}  ▾"),
                    13 | 16 => format!(" {value} ↗"),
                    _ => format!(" ‹  {value}  ›"),
                };
                f.render_widget(Paragraph::new(text).fg(accent()).bg(bg), right);
                if !matches!(id, 3 | 13 | 16) {
                    self.hits.register(
                        Rect {
                            width: 3.min(right.width),
                            ..right
                        },
                        Hit::Value(i, true),
                    )
                }
            }
        }
        let note = if self.list.notice.is_empty() {
            format!(
                " {}   ·   Tab    {}",
                categories[self.group],
                tr("common.change")
            )
        } else if self.job.is_some() {
            format!(" ◷  {}", self.list.notice)
        } else {
            format!(" ✓  {}", self.list.notice)
        };
        f.render_widget(
            Paragraph::new(note)
                .fg(if self.list.notice.is_empty() {
                    MUTED
                } else {
                    MINT
                })
                .bg(ui::SURFACE),
            foot,
        );
        let id = self.id();
        if let Some(menu) = &mut self.dropdown {
            menu.anchor(self.anchor);
            let labels = if id == 0 {
                [
                    tr("common.lavender"),
                    tr("common.mint"),
                    tr("common.pink"),
                    "Cyan",
                ]
            } else {
                [
                    tr("common.bottom"),
                    tr("common.top"),
                    tr("common.left"),
                    tr("common.right"),
                ]
            };
            menu.draw(f, r, &labels)
        }
    }
}
