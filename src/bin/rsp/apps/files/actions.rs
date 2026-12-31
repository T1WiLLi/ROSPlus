use super::*;
use crossterm::event::KeyCode::*;
use std::os::unix::fs::MetadataExt;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Open,
    Edit,
    Details,
    Copy,
    Pin,
    Parent,
    Hidden,
    Sort,
    Start,
    Refresh,
    Pins,
}

type Item = (char, &'static str, Action);
pub(super) struct Menu {
    anchor: Option<Position>,
    title: String,
    items: Vec<Item>,
    cursor: usize,
    first: usize,
}
impl Menu {
    fn bounds(&mut self, r: Rect) -> (Rect, usize) {
        let w = 35.min(r.width);
        let h = (self.items.len() as u16 + 2).min(r.height);
        let p = self
            .anchor
            .unwrap_or(Position::new((r.width - w) / 2, (r.height - h) / 2));
        let x = r.x + p.x.min(r.width - w);
        let y = r.y + p.y.min(r.height - h);
        let rows = h as usize - 2;
        self.first = self
            .first
            .min(self.cursor)
            .min(self.items.len() - rows)
            .max((self.cursor + 1).saturating_sub(rows));
        (Rect::new(x, y, w, h), self.first)
    }
    pub(super) fn draw(&mut self, f: &mut Frame, r: Rect) {
        use ratatui::widgets::Paragraph;
        let (area, first) = self.bounds(r);
        crate::core::panel::panel(f, area, BG, accent(), &self.title);
        for (n, (key, label, _)) in self
            .items
            .iter()
            .skip(first)
            .take(area.height as usize - 2)
            .enumerate()
        {
            let selected = n + first == self.cursor;
            let row = Rect::new(area.x + 1, area.y + 1 + n as u16, area.width - 2, 1);
            f.render_widget(
                Paragraph::new(format!(" {}  {}", key.to_ascii_uppercase(), tr(label)))
                    .bg(if selected { accent() } else { BAR })
                    .fg(if selected { BG } else { TEXT }),
                row,
            );
        }
    }
    pub(super) fn hover(&mut self, r: Rect, x: u16, y: u16) -> Option<Action> {
        let (area, first) = self.bounds(r);
        let body = area.inner(Margin::new(1, 1));
        if !body.contains((x, y).into()) {
            return None;
        }
        self.cursor = first + (y - body.y) as usize;
        Some(self.items[self.cursor].2)
    }
}
impl Files {
    pub(super) fn show_menu(&mut self, at: Option<Position>, on_entry: bool) {
        use Action::*;
        self.last = None;
        let mut items: Vec<Item> = vec![];
        let title = if let Some(e) = self.selected().filter(|_| on_entry) {
            let pinned = self.pins.contains(&e.path);
            if e.dir {
                items.push(('o', "files.open_dir", Open));
            } else if e.regular {
                items.push(('c', "files.preview", Open));
                items.push(('n', "files.edit", Edit));
            }
            if e.dir || e.regular || pinned {
                items.push(('p', if pinned { "files.unpin" } else { "files.pin" }, Pin));
            }
            items.push(('y', "files.copy_path", Copy));
            items.push(('i', "files.details", Details));
            if self.pinned() {
                items.push(('l', "files.location", Parent));
            }
            e.name.clone()
        } else {
            items.push((
                '*',
                if self.pinned() {
                    "files.home"
                } else {
                    "files.pinned"
                },
                Pins,
            ));
            items.push((
                'a',
                if self.options.start_pinned {
                    "files.start_home"
                } else {
                    "files.start_pinned"
                },
                Start,
            ));
            if !self.pinned() {
                items.push((
                    'h',
                    if self.options.hidden {
                        "files.hide_dots"
                    } else {
                        "files.show_dots"
                    },
                    Hidden,
                ));
            }
            items.push((
                's',
                if self.options.sort_size {
                    "files.sort_name"
                } else {
                    "files.sort_size"
                },
                Sort,
            ));
            items.push(('r', "files.refresh", Refresh));
            tr("app.files").into()
        };
        self.mode = Mode::Menu;
        self.menu = Some(Menu {
            anchor: at,
            title,
            items,
            cursor: 0,
            first: 0,
        });
    }
    pub(super) fn dismiss(&mut self) {
        self.mode = Mode::Browse;
        self.menu = None;
    }
    pub(super) fn menu_key(&mut self, k: KeyCode) {
        let Some(m) = &mut self.menu else { return };
        let n = m.items.len();
        let choice = match k {
            Esc | Backspace => return self.dismiss(),
            Up | BackTab => {
                m.cursor = (m.cursor + n - 1) % n;
                return;
            }
            Down | Tab => {
                m.cursor = (m.cursor + 1) % n;
                return;
            }
            Enter => Some(m.items[m.cursor].2),
            Char(c) => m.items.iter().find(|i| i.0 == c).map(|i| i.2),
            _ => None,
        };
        if let Some(action) = choice {
            self.act(action);
        }
    }
    pub(super) fn act(&mut self, action: Action) {
        use Action::*;
        self.dismiss();
        self.last = None;
        match action {
            Open | Edit => self.open(matches!(action, Edit)),
            Refresh => self.refresh(),
            Pins => {
                let target = if self.pinned() {
                    self.places[0].1.clone()
                } else {
                    PathBuf::new()
                };
                self.visit(target, 0)
            }
            Sort | Start | Hidden => {
                match action {
                    Sort => self.options.sort_size = !self.options.sort_size,
                    Start => self.options.start_pinned = !self.options.start_pinned,
                    _ => self.options.hidden = !self.options.hidden,
                }
                self.resort();
                self.store_options();
            }
            Details => self.details(),
            Copy | Pin | Parent => {
                let Some(entry) = self.selected() else { return };
                let path = entry.path.clone();
                if matches!(action, Parent) {
                    if let Some(p) = path.parent() {
                        self.visit(p.to_owned(), 0);
                        self.select_path(&path);
                    }
                    return;
                }
                if matches!(action, Pin) && self.pins.contains(&path) {
                    self.pins.retain(|p| p != &path);
                    if self.pinned() {
                        self.refresh();
                    }
                    return self.store_options();
                }
                let Some(text) = path.to_str().filter(|s| !s.chars().any(char::is_control)) else {
                    self.popup = Some(Popup::warning(tr("files.invalid_path")));
                    return;
                };
                if matches!(action, Copy) {
                    self.request = Some(Request::Copy(text.into()));
                    self.list.notice = tr("common.copied_alt_v").into();
                } else if self.pins.len() >= 64 {
                    self.popup = Some(Popup::warning(tr("files.pin_limit")));
                } else if entry.dir || entry.regular {
                    self.pins.push(path);
                    self.store_options();
                }
            }
        }
    }
    fn store_options(&mut self) {
        let mut p = preferences();
        p.pins = self.pins.clone();
        p.files = self.options;
        if save(p).is_err() {
            self.popup = Some(Popup::warning(tr("common.session_only")));
        } else {
            self.list.notice = tr("common.saved").into();
        }
    }
    fn details(&mut self) {
        let Some(e) = self.selected() else { return };
        let m = match checked(&e.path).and_then(fs::symlink_metadata) {
            Ok(m) => m,
            Err(err) => return self.fail(err),
        };
        let mut lines = vec![
            safe(&e.path.to_string_lossy()),
            String::new(),
            format!("{}  {} B", tr("files.size"), m.len()),
            format!("UTC  {}", modified(&m)),
            format!("UID  {}    GID  {}", m.uid(), m.gid()),
            format!("{}  {:04o}", tr("files.mode"), m.mode() & 0o7777),
        ];
        if !m.is_file() {
            lines.remove(2);
        }
        self.report = Some((
            format!("{} · {}", tr("files.details"), e.name),
            Report::new(lines),
        ));
    }
}
