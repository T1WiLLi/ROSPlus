mod draw;
#[cfg(test)]
mod tests;
use crate::core::background::MAX_QUALITY;
use crate::core::ui::{self, Choice, ContextMenu, Controls};
use crate::core::{list::ListState, metrics::Status, preferences::*, program::*};
use crate::plugins::popup::Popup;
use crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::prelude::*;
use ratatui::widgets::Paragraph;
#[derive(Clone, Copy)]
enum Hit {
    Category(usize),
    Value(usize, bool),
    Key(KeyCode),
}
const GROUPS: [&[usize]; 5] = [
    &[0, 5, 11, 21, 12],
    &[3, 10, 16, 1, 2],
    &[4, 15, 14, 13],
    &[6, 7, 8, 9],
    &[17, 18, 19, 20],
];
#[derive(Default)]
pub struct Settings {
    group: usize,
    hits: Controls<Hit>,
    dropdown: Option<ContextMenu>,
    anchor: Rect,
    popup: Option<Popup>,
    list: ListState,
    query: String,
    editing: bool,
    job: Option<std::sync::mpsc::Receiver<Result<(), &'static str>>>,
}
impl Settings {
    fn change(&mut self, next: bool) {
        let mut p = preferences();
        match self.id() {
            0 => p.theme = (p.theme + if next { 1 } else { THEMES.len() - 1 }) % THEMES.len(),
            1 => cycle_language(&mut p, next),
            3 => p.bar = (p.bar + if next { 1 } else { 3 }) % 4,
            4 => p.hide_wallpaper = !p.hide_wallpaper,
            5 => p.colored_border = !p.colored_border,
            6 => p.hide_widgets = !p.hide_widgets,
            7 => p.ram_percent = !p.ram_percent,
            8 => p.disk_percent = !p.disk_percent,
            9 => p.disk_used = !p.disk_used,
            10 => p.no_snap = !p.no_snap,
            11 => p.compact = !p.compact,
            12 => p.hide_hints = !p.hide_hints,
            13 => {
                if self.job.is_none() {
                    self.editing = true;
                    self.query.clear();
                    self.list.notice.clear()
                }
                return;
            }
            14 => {
                p.quality = if next {
                    (quality() + 1).min(MAX_QUALITY)
                } else {
                    (quality() - 1).max(1)
                }
            }
            15 => p.cycle_source(next, crate::core::background::cached()),
            16 => p.positions = [None; 32],
            17 => p.files.start_pinned = !p.files.start_pinned,
            18 => p.files.hidden = !p.files.hidden,
            19 => p.files.sort_size = !p.files.sort_size,
            21 => p.reduce_motion = !p.reduce_motion,
            20 => p.files.hide_sidebar = !p.files.hide_sidebar,
            2 => {
                p.offset = match (p.offset, next) {
                    (None, true) => Some(0),
                    (None, false) => Some(-1),
                    (Some(14), true) => Some(-12),
                    (Some(-12), false) => Some(14),
                    (Some(-1), true) | (Some(0), false) => None,
                    (Some(n), _) => Some(if next { n + 1 } else { n - 1 }),
                }
            }
            _ => return,
        }
        self.store(p)
    }
    fn store(&mut self, p: Preferences) {
        let saved = save(p);
        self.list.notice = if saved.is_ok() {
            tr("common.saved")
        } else {
            {
                self.popup = Some(Popup::warning(tr("common.session_only")));
                ""
            }
        }
        .into();
    }
    pub fn poll_image(&mut self) -> bool {
        let Some(rx) = &self.job else { return false };
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            _ => Err("Image"),
        };
        self.job = None;
        self.list.notice = match result {
            Ok(()) => {
                let mut p = preferences();
                p.custom = true;
                p.banner = false;
                p.hide_wallpaper = false;
                if save(p).is_ok() {
                    use crate::plugins::notifications::{Level, Notification};
                    let _ = Notification::new("app.settings", Level::Success, "common.image_saved")
                        .send();
                    tr("common.image_saved")
                } else {
                    {
                        self.popup = Some(Popup::warning(tr("common.session_only")));
                        ""
                    }
                }
            }
            Err(msg) => {
                let reason = match msg {
                    "Max 8 MiB" => "error.image_size",
                    "Cache" | "HOME" => "error.image_cache",
                    "HTTPS" | "URL / HTTPS" => "error.https",
                    _ => "error.image",
                };
                self.popup = Some(Popup::error(tr(reason)));
                ""
            }
        }
        .into();
        true
    }

    fn input(&mut self, k: KeyCode) {
        use KeyCode::*;
        if self.editing {
            match k {
                Enter => {
                    let url = std::mem::take(&mut self.query);
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.job = Some(rx);
                    self.editing = false;
                    self.list.notice = tr("common.downloading").into();
                    std::thread::spawn(move || {
                        let _ = tx.send(crate::core::background::download(url));
                    });
                }
                Esc => {
                    self.query.clear();
                    self.editing = false
                }
                Backspace => {
                    self.query.pop();
                }
                Char(c) if !c.is_control() && self.query.len() < 2048 => self.query.push(c),
                _ => {}
            }
            return;
        }

        if let Some(menu) = &mut self.dropdown {
            let result = menu.key(k);
            self.pick(result);
            return;
        }
        match k {
            Tab | BackTab => self.category((self.group + if k == Tab { 1 } else { 4 }) % 5),
            Enter | Char(' ') => self.activate(),
            Left | Right => self.change(k != Left),
            _ => {
                if self.job.is_none() {
                    self.list.notice.clear();
                }
                self.list.navigate(k)
            }
        }
    }
}
impl Program for Settings {
    fn label(&self) -> &'static str {
        tr("common.settings")
    }
}
impl UiApplication for Settings {
    fn take_popup(&mut self) -> Option<Popup> {
        self.popup.take()
    }
    fn dimensions(&self) -> (u16, u16) {
        (78, 19)
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        self.input(k.code)
    }
    fn mouse(&mut self, e: MouseEvent, _: Rect, _: &Status) {
        use crossterm::event::MouseEventKind::*;
        if let Some(menu) = &mut self.dropdown {
            let result = menu.mouse(e);
            self.pick(result);
            return;
        }
        match e.kind {
            ScrollDown => return self.input(KeyCode::Down),
            ScrollUp => return self.input(KeyCode::Up),
            _ => {}
        }
        match self.hits.click(e) {
            Some(Hit::Category(i)) if !self.editing => self.category(i),
            Some(Hit::Value(i, dec)) if !self.editing => {
                self.list.idx = i;
                if dec {
                    self.change(false)
                } else {
                    self.activate()
                }
            }
            Some(Hit::Key(k)) => self.input(k),
            _ => {}
        }
    }
    fn editing(&self) -> bool {
        self.editing || self.dropdown.is_some()
    }
    fn paste(&mut self, v: &str) {
        if self.editing {
            for c in v.chars().take(2048) {
                if !c.is_control() {
                    self.input(KeyCode::Char(c))
                }
            }
        }
    }

    fn draw(&mut self, f: &mut Frame, r: Rect, _: &Status) {
        self.render(f, r)
    }
    fn poll(&mut self) -> Update {
        if self.poll_image() {
            Update::Wallpaper
        } else {
            Update::Idle
        }
    }
    fn pending(&self) -> bool {
        self.job.is_some()
    }
}

pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Settings::default()))
}
