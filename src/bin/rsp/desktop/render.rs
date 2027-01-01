use super::*;

impl Desk {
    pub(super) fn draw(&mut self, f: &mut Frame, s: &Status) {
        self.buttons.clear();
        let r = f.area();
        if r.width < 54 || r.height < 15 {
            self.picture = None;
            fill(f, r, INK);
            text(f, 0, 0, "ROSPlus · 54 × 15 minimum · F12", fg(TEXT));
            return;
        }
        let (a, bar, status) = layout(r, apps::bar());
        if apps::wallpaper() {
            let key = (apps::source(), apps::quality());
            if self.wall_key != key || self.wall.as_ref().is_none_or(|b| b.area != r) {
                self.wall_key = key;
                self.picture = None;
                self.wall = Some(match key.0 {
                    apps::Wallpaper::Banner => {
                        wallpaper::banner(r, key.1, self.cell_pixels, &mut self.picture)
                    }
                    apps::Wallpaper::Custom => crate::core::background::load()
                        .map(|img| {
                            if key.1 >= 8 {
                                self.picture = self
                                    .cell_pixels
                                    .and_then(|cell| sixel::Picture::new(&img, r, cell, key.1));
                            }
                            crate::core::background::paint(r, &img, key.1.min(7))
                        })
                        .unwrap_or_else(|| wallpaper(r)),
                    apps::Wallpaper::Mountains => wallpaper(r),
                });
            }
            f.buffer_mut().clone_from(self.wall.as_ref().unwrap());
        } else {
            self.picture = None;
            self.wall = None;
            fill(f, r, INK)
        }
        let acc = apps::accent();
        let temp = s.temp.map_or("—".into(), |v| format!("{v:.0}°C"));
        let right = format!(
            "Uptime {}h {:02}m · SoC {temp}",
            s.uptime / 3600,
            s.uptime / 60 % 60
        );
        let space = a.width.saturating_sub(right.chars().count() as u16 + 4);
        fill(f, status, INK);
        let left = if space >= 32 {
            format!(
                "ROSPlus {}   {}  {}",
                s.version,
                tr("common.host"),
                s.hostname
            )
        } else {
            "ROSPlus".into()
        };
        f.buffer_mut()
            .set_stringn(a.x + 2, status.y, left, space as usize, fg(acc).bold());
        text(
            f,
            a.right() - right.chars().count() as u16 - 2,
            status.y,
            &right,
            fg(TEAL),
        );
        let (rp, dp, used) = apps::units();
        let disk = if used { s.disk_used } else { s.disk_available };
        let val = |num: u64, den: u64, pct: bool, unit: &str, scale: f64| {
            if pct {
                format!("{:.1}%", 100. * num as f64 / den.max(1) as f64)
            } else {
                format!("{:.1} {unit}", num as f64 / scale)
            }
        };
        let cards = apps::widgets() && a.height >= 19 && a.width >= 60;
        if cards {
            let slots = Layout::horizontal([Constraint::Ratio(1, 3); 3]).split(Rect::new(
                a.x + 1,
                a.y + 2,
                a.width - 2,
                5,
            ));
            for (i, (title, v, col)) in [
                ("CPU", format!("{:.1}%", s.cpu), BLUE),
                ("RAM", val(s.ram_used, s.ram_total, rp, "Mo", 1e6), acc),
                (
                    if used {
                        tr("common.disk_used")
                    } else {
                        tr("common.disk_free")
                    },
                    val(disk, s.disk_total, dp, "Go", 1e9),
                    GREEN,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let mut b = slots[i];
                let area = self.item_rect(i, Rect::new(b.x, b.y, b.width - 1, b.height), a);
                b.x = area.x;
                b.y = area.y;
                fill(f, area, FACE);
                let x = b.x + 1;
                let y = b.y + 1;
                let title = if i == 2 && b.width < 26 {
                    if used {
                        tr("common.sd_used")
                    } else {
                        tr("common.sd_free")
                    }
                } else {
                    title
                };
                text(f, x, y, title, fg(DIM).bold());
                text(f, b.right() - v.len() as u16 - 3, y, &v, fg(col).bold());
                let plot = Rect::new(x, y + 1, b.width - 3, 2);
                if i == 0 {
                    f.render_widget(
                        Sparkline::default()
                            .direction(RenderDirection::RightToLeft)
                            .data(&self.history)
                            .max(100)
                            .fg(col),
                        plot,
                    )
                } else {
                    let ratio = if i == 1 {
                        s.ram_used as f64 / s.ram_total.max(1) as f64
                    } else {
                        disk as f64 / s.disk_total.max(1) as f64
                    };
                    let count = (plot.width as f64 * ratio).ceil() as usize;
                    text(f, x, y + 2, &"━".repeat(plot.width as usize), fg(HI));
                    text(
                        f,
                        x,
                        y + 2,
                        &"━".repeat(count.min(plot.width as usize)),
                        fg(col),
                    )
                }
                self.buttons
                    .push((area, Cmd::Item(i, if i == 2 { 1 } else { 2 })));
            }
        }
        let count = APPS.len() as u16;
        let cols = if a.width >= 79 {
            count.min((a.width - 2) / 11)
        } else if a.width >= 46 {
            4
        } else {
            3
        };
        let cell = ((a.width - 2) / cols).min(16);
        let left = a.x + (a.width - cell * cols) / 2;
        let y0 = a.y + if cards { 8 } else { 2 };
        let dy = if (a.bottom() - y0) >= count.div_ceil(cols) * 5 + 1 {
            5
        } else {
            4
        };
        for i in 0..count {
            let x = left + (i % cols) * cell;
            let y = y0 + i / cols * dy;
            if y + 3 >= a.bottom() {
                break;
            }
            let hit = self.item_rect(
                i as usize + 3,
                Rect::new(x, y, cell, if apps::compact() { 2 } else { 4 }),
                a,
            );
            let (x, y) = (hit.x, hit.y);
            let j = i as usize;
            let hot =
                self.hot(hit) || self.keyboard && self.selected == j && self.active().is_none();
            if apps::compact() {
                icon_line(
                    f,
                    Rect::new(x, y, cell, 1),
                    APPS[j].sign,
                    APPS[j].color,
                    hot,
                )
            } else {
                for k in 0..3 {
                    icon_line(
                        f,
                        Rect::new(x, y + k, cell, 1),
                        APPS[j].icon[k as usize],
                        APPS[j].color,
                        hot,
                    )
                }
            }
            icon_line(
                f,
                Rect::new(x, hit.bottom() - 1, cell, 1),
                name(j),
                TEXT,
                hot,
            );
            self.buttons.push((hit, Cmd::Item(j + 3, j)));
        }
        if a.height >= 20 && (apps::hints() || !self.notice.is_empty()) {
            let label = if self.notice.is_empty() {
                tr("common.f1_help_f2_terminal_search")
            } else {
                &self.notice
            };
            text(f, a.x + 2, a.bottom() - 1, label, fg(DIM))
        }
        let active = self.active();
        let hover = self.hover;
        let menu = self.menu;
        for (idx, w) in self.wins.iter_mut().enumerate() {
            if w.mini {
                continue;
            }
            let top = Some(idx) == active;
            let r = w.area(a);
            let edge = if !top {
                DIM
            } else if apps::colored_border() {
                acc
            } else {
                Color::White
            };
            crate::core::panel::panel(f, r, FACE, edge, "");
            for (n, color) in [
                Color::Rgb(255, 95, 87),
                Color::Rgb(255, 189, 46),
                Color::Rgb(40, 200, 64),
            ]
            .iter()
            .enumerate()
            {
                let x = r.x + 2 + n as u16 * 2;
                let symbol = if top
                    && hover.is_some_and(|(col, row)| {
                        row == r.y && (x - u16::from(n == 0)..=x + 1).contains(&col)
                    }) {
                    ["×", "−", "+"][n]
                } else {
                    "●"
                };
                text(f, x, r.y, symbol, fg(*color).bold());
                if n < 2 {
                    text(f, x + 1, r.y, " ", fg(FACE))
                }
            }
            let title = format!(" {} ", w.title());
            let tx = r.right().saturating_sub(title.chars().count() as u16 + 2);
            if tx > r.x + 7 {
                text(
                    f,
                    tx,
                    r.y,
                    &title,
                    fg(INK).bg(if top { acc } else { DIM }).bold(),
                );
            }
            if !w.max {
                text(f, r.right() - 1, r.bottom() - 1, "◢", fg(edge))
            }
            let body = inner(r);
            w.view
                .set_focus(top && menu.is_none() && self.modal.is_none());
            let pointer = if top && menu.is_none() && self.modal.is_none() {
                hover
            } else {
                None
            };
            crate::core::ui::window(f, r, pointer, |f| w.view.draw(f, body, s));
            if let Some(Drag::Select(id, p, q)) = self.drag {
                if w.id == id {
                    let (p, q) = if (p.1, p.0) > (q.1, q.0) {
                        (q, p)
                    } else {
                        (p, q)
                    };
                    for line in p.1..=q.1 {
                        let start = if line == p.1 { p.0 } else { 0 };
                        let end = if line == q.1 { q.0 + 1 } else { body.width };
                        f.buffer_mut().set_style(
                            Rect::new(body.x + start, body.y + line, end.saturating_sub(start), 1),
                            Style::new().bg(HI),
                        );
                    }
                }
            }
        }
        if let Some(target) = self.preview {
            f.render_widget(
                Block::bordered()
                    .border_type(BorderType::Thick)
                    .border_style(fg(acc))
                    .title(tr("common.snap")),
                target,
            )
        }
        self.update_toast(f, a);
        self.taskbar(f, bar, s);
        if let Some(menu) = self.menu {
            self.buttons.clear();
            self.popup(f, a, menu);
        }
        if let Some((_, dialog)) = &self.modal {
            dialog.draw(f, a)
        }
    }
}
