use super::*;

impl Desk {
    pub(super) fn window_actions(&self, id: usize) -> [(&'static str, Cmd); 4] {
        let first = if self.index(id).is_some_and(|i| self.wins[i].mini) {
            (tr("window.restore"), Cmd::Focus(id))
        } else {
            (tr("common.minimize"), Cmd::Hide(id))
        };
        [
            first,
            (tr("common.maximize_restore"), Cmd::Zoom(id)),
            (tr("common.fit_content"), Cmd::Fit(id)),
            (tr("common.close"), Cmd::Close(id)),
        ]
    }
    pub(super) fn popup(&mut self, f: &mut Frame, a: Rect, m: Menu) {
        let mut list = vec![];
        let (width, height, title) = match m {
            Menu::Notifications => return self.draw_inbox(f, a),
            Menu::Calendar => (29, 12, tr("common.calendar")),
            Menu::Start => (48, 14, tr("common.profile_alt")),
            Menu::Search => (38, APPS.len() as u16 + 4, tr("common.applications")),
            Menu::Context(..) => (25, 6, tr("common.window")),
            Menu::Help => (56, 14, tr("common.shortcuts")),
            Menu::Quit => (44, 6, tr("common.end_session")),
            Menu::Power => {
                list = vec![
                    (tr("common.power_controls"), Cmd::Open(5)),
                    (tr("common.sign_out"), Cmd::Quit),
                ];
                let width = list
                    .iter()
                    .map(|(s, _)| Line::from(*s).width())
                    .max()
                    .unwrap_or(0);
                (width.max(9) as u16 + 4, list.len() as u16 + 2, "ROSPlus")
            }
        };
        let mut p = bounded(Rect::new(a.x, a.y, width, height), a);
        if apps::bar() == 0 || (apps::bar() >= 2 && matches!(m, Menu::Calendar | Menu::Power)) {
            p.y = a.bottom() - p.height;
        }
        if m == Menu::Calendar || m == Menu::Power || apps::bar() == 3 {
            p.x = a.right() - p.width
        }
        if let Menu::Context(_, x, y) = m {
            p = bounded(Rect::new(x, y, p.width, p.height), a);
        }
        if matches!(m, Menu::Quit | Menu::Help) {
            p.x = a.x + (a.width - p.width) / 2;
            p.y = a.y + (a.height - p.height) / 2;
        }
        crate::core::panel::panel(f, p, FACE, Color::White, title);
        let x = p.x + 1;
        let y = p.y + 1;
        let w = p.width - 2;
        let acc = apps::accent();
        match m {
            Menu::Search => {
                f.render_widget(
                    Paragraph::new(format!(" / {}▏", self.query)).fg(acc).bg(HI),
                    Rect::new(x, y, w, 1),
                );
                let results = self.matches();
                if results.is_empty() {
                    center(f, Rect::new(x, y + 3, w, 1), tr("common.no_results"), DIM)
                }
                let page = p.height as usize - 4;
                let first = (self.selected + 1).saturating_sub(page);
                for (j, i) in results.into_iter().skip(first).take(page).enumerate() {
                    let r = Rect::new(x, y + 2 + j as u16, w, 1);
                    if j + first == self.selected {
                        fill(f, r, HI)
                    }
                    self.button(
                        f,
                        r,
                        &format!("{}  {}", APPS[i].sign, name(i)),
                        APPS[i].color,
                        Cmd::Open(i),
                    );
                }
            }
            Menu::Start => {
                for (n, line) in self.profile.iter().take(6).enumerate() {
                    f.render_widget(
                        Paragraph::new(line.as_str()).fg(if n == 0 { acc } else { TEXT }),
                        Rect::new(x + 1, y + n as u16, w - 2, 1),
                    )
                }
                list = vec![
                    (tr("common.applications_alt"), Cmd::Search),
                    (tr("common.s_settings"), Cmd::Open(6)),
                    (tr("common.m_system_tools"), Cmd::Open(5)),
                    (tr("common.desktop"), Cmd::Desktop),
                    (tr("common.sign_out"), Cmd::Quit),
                ];
            }
            Menu::Quit => {
                center(
                    f,
                    Rect::new(x, y, w, 1),
                    tr("common.all_terminals_will_close"),
                    TEXT,
                );
                list = vec![
                    (tr("common.cancel"), Cmd::Cancel),
                    (tr("common.sign_out"), Cmd::Quit),
                ]
            }
            Menu::Power | Menu::Notifications => {}
            Menu::Context(id, ..) => list = self.window_actions(id).to_vec(),
            Menu::Help => {
                let tips = [
                    tr("help.line_1"),
                    tr("help.line_2"),
                    tr("help.line_3"),
                    tr("help.line_4"),
                    tr("help.line_5"),
                    tr("help.line_6"),
                    tr("help.line_7"),
                    tr("help.line_8"),
                    tr("help.line_9"),
                    tr("help.line_10"),
                ];
                for (n, msg) in tips.into_iter().enumerate() {
                    f.render_widget(
                        Paragraph::new(msg).fg(if n < 5 { acc } else { TEXT }),
                        Rect::new(x + 1, y + n as u16, w - 2, 1),
                    )
                }
            }
            Menu::Calendar => {
                let (ty, tm, td) = apps::date();
                let z = ty * 12 + tm as i32 - 1 + self.month;
                let year = z.div_euclid(12);
                let month = z.rem_euclid(12) as u32 + 1;
                self.button(f, Rect::new(x, y, 3, 1), "◀", acc, Cmd::Prev);
                self.button(f, Rect::new(x + w - 3, y, 3, 1), "▶", acc, Cmd::Next);
                center(
                    f,
                    Rect::new(x + 3, y, w - 6, 1),
                    &format!("{month:02} / {year}"),
                    TEXT,
                );
                text(f, x + 1, y + 2, tr("common.mo_tu_we_th_fr_sa_su"), fg(DIM));
                let mut t = year;
                if month < 3 {
                    t -= 1
                }
                let start = (t + t / 4 - t / 100
                    + t / 400
                    + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][month as usize - 1])
                    .rem_euclid(7) as u16;
                let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
                let days = match month {
                    2 if leap => 29,
                    2 => 28,
                    4 | 6 | 9 | 11 => 30,
                    _ => 31,
                };
                for day in 1..=days {
                    let idx = start + day - 1;
                    text(
                        f,
                        x + 1 + idx % 7 * 4,
                        y + 3 + idx / 7,
                        &format!("{day:2}"),
                        if (year, month, day as u32) == (ty, tm, td) {
                            fg(INK).bg(acc).bold()
                        } else {
                            fg(TEXT)
                        },
                    )
                }
                self.button(
                    f,
                    Rect::new(x, y + 9, w, 1),
                    tr("common.today"),
                    acc,
                    Cmd::Today,
                )
            }
        }
        let start = p.bottom() - 1 - list.len() as u16;
        for (n, (label, c)) in list.into_iter().enumerate() {
            let row = Rect::new(x, start + n as u16, w, 1);
            if matches!(m, Menu::Context(..)) && self.keyboard && self.selected == n {
                fill(f, row, HI);
            }
            self.button(
                f,
                row,
                label,
                if matches!(c, Cmd::Quit | Cmd::Close(_)) {
                    PINK
                } else {
                    acc
                },
                c,
            )
        }
    }
}
