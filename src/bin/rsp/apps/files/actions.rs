use super::*;
use crate::core::ui::{Choice, ContextMenu};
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
    popup: ContextMenu,
}
impl Menu {
    pub(super) fn draw(&mut self, f: &mut Frame, r: Rect) {
        let p = self.anchor.unwrap_or(Position::new(
            r.width.saturating_sub(30) / 2,
            r.height.saturating_sub(self.items.len() as u16 + 2) / 2,
        ));
        self.popup.anchor(Rect::new(r.x + p.x, r.y + p.y, 1, 0));
        let labels: Vec<_> = self
            .items
            .iter()
            .map(|(key, label, _)| format!("{}  {}", key.to_ascii_uppercase(), tr(label)))
            .collect();
        self.popup.popup(
            f,
            r,
            &self.title,
            &labels.iter().map(String::as_str).collect::<Vec<_>>(),
        )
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
            popup: ContextMenu::new(Rect::default(), items.len(), 0),
            items,
        });
    }
    pub(super) fn dismiss(&mut self) {
        self.mode = Mode::Browse;
        self.menu = None;
    }
    pub(super) fn menu_key(&mut self, k: KeyCode) {
        let Some(m) = &mut self.menu else { return };
        if let Char(c) = k {
            if let Some((_, _, action)) = m.items.iter().find(|i| i.0 == c) {
                let action = *action;
                self.act(action);
                return;
            }
        }
        let result = m.popup.key(k);
        self.choose_menu(result)
    }
    pub(super) fn menu_mouse(&mut self, e: MouseEvent) {
        if let Some(m) = &mut self.menu {
            let result = m.popup.mouse(e);
            self.choose_menu(result)
        }
    }
    fn choose_menu(&mut self, result: Choice) {
        match result {
            Choice::Dismiss => self.dismiss(),
            Choice::Pick(i) => {
                if let Some(m) = &self.menu {
                    self.act(m.items[i].2)
                }
            }
            Choice::Wait => {}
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
