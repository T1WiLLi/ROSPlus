mod actions;
mod reader;
use reader::{cat, checked, modified};
mod draw;
mod input;
#[cfg(test)]
mod tests;
use crate::core::{
    list::ListState,
    metrics::{safe, Status},
    preferences::*,
    program::*,
    report::Report,
};
use crate::plugins::popup::Popup;
use crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::prelude::*;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::Instant,
};

struct Entry {
    path: PathBuf,
    name: String,
    dir: bool,
    size: u64,
    modified: String,
    regular: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Browse,
    Address,
    Filter,
    Menu,
}
struct Files {
    path: PathBuf,
    files: Vec<Entry>,
    shown: Vec<usize>,
    list: ListState,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    places: Vec<(&'static str, PathBuf)>,
    mode: Mode,
    query: String,
    address: String,
    options: FileOptions,
    pins: Vec<PathBuf>,
    menu: Option<actions::Menu>,
    last: Option<(usize, Instant)>,
    popup: Option<Popup>,
    request: Option<Request>,
    edited: Option<PathBuf>,
    report: Option<(String, Report)>,
}
pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(explorer()))
}
fn explorer() -> Files {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/".into());
    let prefs = preferences();
    let mut app = Files {
        path: if prefs.files.start_pinned {
            PathBuf::new()
        } else {
            home.clone()
        },
        files: vec![],
        shown: vec![],
        list: ListState::default(),
        back: vec![],
        forward: vec![],
        places: vec![
            ("files.home", home),
            ("files.pinned", PathBuf::new()),
            ("files.root", "/".into()),
            ("files.config", "/etc".into()),
            ("files.logs", "/var/log".into()),
            ("files.temp", "/tmp".into()),
            ("files.services", "/srv".into()),
        ],
        mode: Mode::Browse,
        query: String::new(),
        address: String::new(),
        options: prefs.files,
        pins: prefs.pins,
        menu: None,
        last: None,
        popup: None,
        request: None,
        edited: None,
        report: None,
    };
    app.refresh();
    app
}
impl Entry {
    fn new(path: PathBuf, meta: Option<fs::Metadata>) -> Self {
        Self {
            name: safe(&path.file_name().unwrap_or_default().to_string_lossy()),
            path,
            size: meta.as_ref().map_or(0, fs::Metadata::len),
            modified: meta.as_ref().map_or_else(String::new, modified),
            dir: meta.as_ref().is_some_and(fs::Metadata::is_dir),
            regular: meta.as_ref().is_some_and(fs::Metadata::is_file),
        }
    }
}
impl Files {
    fn resort(&mut self) {
        let selected = self.selected().map(|e| e.path.clone());
        self.sort();
        if let Some(path) = selected {
            self.select_path(&path);
        }
    }
    fn fail(&mut self, e: io::Error) {
        self.popup = Some(Popup::error(format!("{} · {e}", tr("error.file"))))
    }
    fn selected(&self) -> Option<&Entry> {
        self.shown.get(self.list.idx).map(|i| &self.files[*i])
    }
    fn filter(&mut self) {
        let filter = self.query.to_lowercase();
        self.shown = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                (self.pinned() || self.options.hidden || !e.name.starts_with('.'))
                    && e.name.to_lowercase().contains(&filter)
            })
            .map(|(i, _)| i)
            .collect();
        self.list = ListState::default();
        self.last = None
    }
    fn sort(&mut self) {
        self.files.sort_by(|a, b| {
            b.dir
                .cmp(&a.dir)
                .then_with(|| {
                    if self.options.sort_size {
                        b.size.cmp(&a.size)
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
                .then(a.name.cmp(&b.name))
        });
        self.filter()
    }
    // The empty path is reserved for the virtual list of pinned entries.
    fn pinned(&self) -> bool {
        self.path.as_os_str().is_empty()
    }
    fn select_path(&mut self, path: &Path) {
        if let Some(i) = self.shown.iter().position(|&i| self.files[i].path == path) {
            self.list.idx = i;
        }
    }
    fn refresh(&mut self) {
        let selected = self.selected().map(|e| e.path.clone());
        self.visit(self.path.clone(), 0);
        if let Some(path) = selected {
            self.select_path(&path)
        }
    }
    fn visit(&mut self, path: PathBuf, direction: i8) {
        self.mode = Mode::Browse;
        let (path, entries) = if path.as_os_str().is_empty() {
            (path, None)
        } else {
            match checked(&path).and_then(|p| fs::read_dir(&p).map(|dir| (p, Some(dir)))) {
                Ok(v) => v,
                Err(e) => return self.fail(e),
            }
        };
        if self.path != path {
            match direction {
                -1 => {
                    self.back.pop();
                    self.forward.push(self.path.clone())
                }
                1 => {
                    self.forward.pop();
                    self.back.push(self.path.clone())
                }
                _ => {
                    self.back.push(self.path.clone());
                    self.forward.clear()
                }
            }
            if self.back.len() > 64 {
                self.back.remove(0);
            }
            self.query.clear();
            self.path = path;
        }
        self.files.clear();
        if let Some(entries) = entries {
            for e in entries.flatten().take(4097) {
                if self.files.len() == 4096 {
                    self.popup = Some(Popup::warning(tr("common.4096_entry_limit")));
                    break;
                }
                if let Ok(meta) = e.metadata() {
                    self.files.push(Entry::new(e.path(), Some(meta)));
                }
            }
        } else {
            for p in &self.pins {
                // Keep missing entries removable without following a replaced link.
                let meta = checked(p).and_then(fs::symlink_metadata).ok();
                self.files.push(Entry::new(p.clone(), meta));
            }
        }
        self.sort()
    }
    fn open(&mut self, edit: bool) {
        self.mode = Mode::Browse;
        let Some(e) = self.selected() else { return };
        let path = e.path.clone();
        if e.dir {
            return self.visit(path, 0);
        }
        if !e.regular {
            self.popup = Some(Popup::warning(tr("common.special_path_or_link")));
            return;
        }
        let name = e.name.clone();
        let result = checked(&path).and_then(|p| {
            if !p.is_file() {
                return Err(io::Error::other(tr("common.special_file")));
            }
            if edit {
                if fs::metadata(&p)?.len() > 8 * 1024 * 1024 {
                    return Err(io::Error::other(tr("files.large")));
                }
                if read_regular(&p, 65536)?.contains(&0) {
                    return Err(io::Error::other(tr("common.binary_file")));
                }
                self.edited = Some(path);
                self.request = Some(Request::Edit(p))
            } else {
                self.report = Some((format!("cat · {name}"), Report::new(cat(&p)?)))
            }
            Ok(())
        });
        if let Err(e) = result {
            self.fail(e)
        }
    }
}
impl Program for Files {
    fn label(&self) -> &'static str {
        tr("app.files")
    }
}
impl UiApplication for Files {
    fn set_focus(&mut self, focused: bool) {
        if !focused {
            if self.mode == Mode::Menu {
                self.mode = Mode::Browse;
                self.menu = None;
            }
            return;
        }
        if self.request.is_none() && self.report.is_none() && self.mode == Mode::Browse {
            let options = file_options();
            if self.options != options {
                self.options = options;
                self.resort();
            }
            if self.edited.take().is_some() {
                self.refresh();
            }
        }
    }
    fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }
    fn context_menu(&self) -> bool {
        self.report.is_none()
    }
    fn take_popup(&mut self) -> Option<Popup> {
        self.popup.take()
    }
    fn editing(&self) -> bool {
        self.mode != Mode::Browse
    }
    fn dimensions(&self) -> (u16, u16) {
        (86, (self.shown.len().clamp(8, 19) + 6) as u16)
    }
    fn preferred(&mut self, width: u16) -> (u16, u16) {
        if let Some((_, r)) = &mut self.report {
            let (w, h) = r.preferred(width);
            (w, h.max(7))
        } else {
            self.dimensions()
        }
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        self.input(k)
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        self.pointer(e, r)
    }
    fn paste(&mut self, v: &str) {
        if matches!(self.mode, Mode::Address | Mode::Filter) {
            for c in v.chars().filter(|c| !c.is_control()).take(1024) {
                self.input(KeyEvent::from(KeyCode::Char(c)))
            }
        }
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, _: &Status) {
        self.render(f, r)
    }
}
