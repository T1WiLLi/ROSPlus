//! Shared list, field, confirmation and asynchronous action flow.
use super::{list::ListState, metrics::Status, preferences::*, program::*, report::Report};
use crate::plugins::popup::Popup;
use crossterm::event::{
    KeyCode::{self, *},
    KeyEvent, MouseEvent, MouseEventKind,
};
use ratatui::prelude::*;
use std::sync::mpsc::{self, Receiver};
pub type ResultPage = Result<Page, String>;
pub enum Page {
    Edit(std::path::PathBuf),
    Rows(Vec<Item>),
    Report(Vec<String>),
    Done,
}
#[derive(Clone)]
pub struct Item(pub String, pub String, pub Color);
#[derive(Clone)]
pub struct Action(pub &'static str, pub &'static str);
pub trait Model: Send + 'static {
    const TITLE: &'static str;
    const HEADER: &'static str;
    fn subtitle(_id: &str) -> String {
        tr("common.back").into()
    }
    fn stay(_verb: &str) -> bool {
        false
    }
    fn min_rows() -> usize {
        6
    }
    fn secret(_verb: &str) -> bool {
        false
    }
    fn actions(id: &str) -> Vec<Action>;
    fn run(id: &str, verb: &str, value: &str) -> ResultPage;
    fn field(_verb: &str) -> Option<&'static str> {
        None
    }
    fn direct(_id: &str) -> Option<Action> {
        None
    }
    fn mutable(verb: &str) -> bool {
        !matches!(verb, "info" | "logs")
    }
    fn extra() -> Option<Action> {
        None
    }
}
struct Manager<M> {
    request: Option<Request>,
    rows: Vec<Item>,
    shown: Vec<usize>,
    list: ListState,
    query: String,
    filter: bool,
    target: Option<String>,
    action: Option<Action>,
    value: String,
    stay: bool,
    repeat: Option<String>,
    popup: Option<Popup>,
    work: Option<Receiver<ResultPage>>,
    report: Option<Report>,
    model: std::marker::PhantomData<M>,
    previous: usize,
}
pub fn launch<M: Model>() -> crate::plugins::Launch {
    let mut m = Manager::<M>::new();
    m.run("list");
    Ok(Box::new(m))
}
impl<M: Model> Manager<M> {
    fn new() -> Self {
        Self {
            request: None,
            rows: vec![],
            shown: vec![],
            list: ListState::default(),
            query: String::new(),
            filter: false,
            target: None,
            action: None,
            value: String::new(),
            stay: false,
            repeat: None,
            popup: None,
            work: None,
            report: None,
            model: std::marker::PhantomData,
            previous: 0,
        }
    }
}
impl<M: Model> Manager<M> {
    fn run(&mut self, verb: &'static str) {
        if verb != "info" {
            self.stay = M::stay(verb);
        }
        let id = self.target.clone().unwrap_or_default();
        let value = std::mem::take(&mut self.value);
        let (tx, rx) = mpsc::channel();
        self.work = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(M::run(&id, verb, &value));
        });
    }
    fn reset(&mut self) {
        if self.target.take().is_some() {
            self.list = ListState::default();
            self.list.idx = self.previous;
        }
        self.action = None;
        self.repeat = None;
        self.value.clear()
    }
    fn search(&mut self) {
        let q = self.query.to_lowercase();
        self.shown = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| row.1.to_lowercase().contains(&q).then_some(i))
            .collect();
        self.list = ListState::default()
    }
    fn choose(&mut self, a: Action) {
        if !M::mutable(a.0) {
            self.run(a.0);
            return;
        }
        let field = M::field(a.0);
        self.action = Some(a);
        if field.is_none() {
            self.confirm()
        }
    }
    fn confirm(&mut self) {
        if let Some(a) = &self.action {
            if M::secret(a.0) {
                if let Some(first) = self.repeat.take() {
                    if self.value != first {
                        self.value.clear();
                        self.action = None;
                        self.popup = Some(Popup::error(tr("common.mismatch")));
                        return;
                    }
                } else {
                    self.repeat = Some(std::mem::take(&mut self.value));
                    return;
                }
            }
            let name: &str = if a.0 == "repair" {
                "SSH · Wi-Fi · DNS · NTP"
            } else if matches!(a.0, "create" | "member-create") {
                &self.value
            } else {
                self.target.as_deref().unwrap_or("")
            };
            let message = if matches!(a.0, "private" | "firewall-on") {
                format!("{}? {}", tr(a.1), tr("security.warning"))
            } else {
                format!("{} · {} ?", tr(a.1), name)
            };
            self.popup = Some(Popup::confirm(message));
        }
    }
    fn input(&mut self, k: KeyCode) {
        if self.work.is_some() {
            return;
        }
        if let Some(report) = &mut self.report {
            match k {
                Esc | Backspace | Left => self.report = None,
                _ => report.scroll(k),
            }
            return;
        }
        if self.action.is_some() || self.filter {
            let field = self.action.is_some();
            let text = if field {
                &mut self.value
            } else {
                &mut self.query
            };
            match k {
                Esc => {
                    self.repeat = None;
                    text.clear();
                    self.action = None;
                    self.filter = false
                }
                Enter => {
                    if field {
                        self.confirm()
                    } else {
                        self.filter = false
                    }
                    return;
                }
                Backspace => {
                    text.pop();
                }
                Char(c) if !c.is_control() && text.len() < if field { 2048 } else { 64 } => {
                    text.push(c)
                }
                _ => {}
            }
            if !field {
                self.search()
            }
            return;
        }
        match k {
            Esc | Backspace | Left => {
                if self.target.is_some() {
                    self.reset();
                    if self.stay {
                        self.run("list")
                    }
                } else {
                    self.query.clear();
                    self.search()
                }
            }
            Char('/') if self.target.is_none() => self.filter = true,
            Char('r') if self.target.is_none() => self.run("list"),
            Char('+') if self.target.is_none() => {
                if let Some(a) = M::extra() {
                    self.choose(a)
                }
            }
            Enter | Right => {
                if let Some(id) = &self.target {
                    if let Some(a) = M::actions(id).get(self.list.idx) {
                        self.choose(a.clone())
                    }
                } else if let Some(&i) = self.shown.get(self.list.idx) {
                    let id = self.rows[i].0.clone();
                    self.previous = self.list.idx;
                    self.target = Some(id.clone());
                    self.list = ListState::default();
                    if let Some(a) = M::direct(&id) {
                        self.choose(a);
                        if self.action.is_none() {
                            self.reset()
                        }
                    }
                }
            }
            _ => self.list.navigate(k),
        }
    }
}
impl<M: Model> Program for Manager<M> {
    fn label(&self) -> &'static str {
        tr(M::TITLE)
    }
}
impl<M: Model> UiApplication for Manager<M> {
    fn close(&mut self) -> bool {
        self.work.is_none()
    }
    fn dimensions(&self) -> (u16, u16) {
        if self.action.is_some() {
            return (62, 8);
        }
        if let Some(id) = &self.target {
            (60, M::actions(id).len().max(1) as u16 + 5)
        } else {
            (76, self.rows.len().clamp(M::min_rows(), 17) as u16 + 5)
        }
    }
    fn preferred(&mut self, w: u16) -> (u16, u16) {
        if let Some(r) = &mut self.report {
            r.preferred(w)
        } else {
            self.dimensions()
        }
    }
    fn pending(&self) -> bool {
        self.work.is_some()
    }
    fn poll(&mut self) -> Update {
        let Some(rx) = &self.work else {
            return Update::Idle;
        };
        let res = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return Update::Idle,
            _ => Err(tr("mgr.error").into()),
        };
        self.work = None;
        match res {
            Ok(Page::Edit(path)) => self.request = Some(Request::Edit(path)),
            Ok(Page::Rows(rows)) => {
                let idx = self.list.idx;
                self.rows = rows;
                self.search();
                self.list.idx = idx;
            }
            Ok(Page::Report(v)) => {
                if self
                    .target
                    .as_deref()
                    .is_some_and(|id| M::direct(id).is_some())
                {
                    self.reset()
                }
                self.report = Some(Report::new(v))
            }
            Ok(Page::Done) => {
                use crate::plugins::notifications::{Level, Notification};
                let _ =
                    Notification::new(M::TITLE, Level::Success, "notifications.completed").send();
                if self.stay {
                    self.list = ListState::default();
                } else {
                    self.reset();
                    self.run("list");
                }
                self.list.notice = tr("mgr.done").into()
            }
            Err(e) => {
                self.popup = Some(Popup::error(e));
                if self
                    .target
                    .as_deref()
                    .is_some_and(|id| M::direct(id).is_some())
                {
                    self.reset()
                }
            }
        }
        Update::Redraw
    }
    fn editing(&self) -> bool {
        self.filter || self.action.is_some()
    }
    fn take_popup(&mut self) -> Option<Popup> {
        self.popup.take()
    }
    fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }
    fn answer(&mut self, ok: bool) {
        if let Some(a) = self.action.take() {
            if ok {
                self.run(a.0)
            } else {
                self.value.clear();
                if self
                    .target
                    .as_deref()
                    .is_some_and(|id| M::direct(id).is_some())
                {
                    self.reset()
                }
            }
        }
    }
    fn paste(&mut self, v: &str) {
        if self.action.as_ref().is_some_and(|a| M::secret(a.0)) {
            if v.chars().any(char::is_control) || self.value.len() + v.len() > 128 {
                self.reset();
                self.popup = Some(Popup::error(tr("common.invalid_secret")));
            } else {
                self.value.push_str(v)
            }
            return;
        }
        if self.editing() {
            for c in v.trim().chars().take(2048) {
                self.input(Char(c))
            }
        }
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        let direct = self
            .target
            .as_deref()
            .is_some_and(|id| M::direct(id).is_some());
        self.input(k.code);
        if direct && k.code == Esc {
            self.reset()
        }
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, s: &Status) {
        self.handle_mouse(e, r, s)
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, s: &Status) {
        self.render(f, r, s)
    }
}
mod mouse;
mod render;
#[cfg(test)]
mod tests;
