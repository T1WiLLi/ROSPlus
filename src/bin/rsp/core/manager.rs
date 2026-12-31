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
    rows: Vec<Item>,
    shown: Vec<usize>,
    list: ListState,
    query: String,
    filter: bool,
    target: Option<String>,
    action: Option<Action>,
    value: String,
    popup: Option<Popup>,
    work: Option<Receiver<ResultPage>>,
    report: Option<Report>,
    model: std::marker::PhantomData<M>,
    previous: usize,
}
pub fn launch<M: Model>() -> crate::plugins::Launch {
    let mut m = Manager::<M> {
        rows: vec![],
        shown: vec![],
        list: ListState::default(),
        query: String::new(),
        filter: false,
        target: None,
        action: None,
        value: String::new(),
        popup: None,
        work: None,
        report: None,
        model: std::marker::PhantomData,
        previous: 0,
    };
    m.run("list");
    Ok(Box::new(m))
}
impl<M: Model> Manager<M> {
    fn run(&mut self, verb: &'static str) {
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
            let name: &str = if a.0 == "repair" {
                "SSH · Wi-Fi · DNS · NTP"
            } else if a.0 == "create" {
                &self.value
            } else {
                self.target.as_deref().unwrap_or("")
            };
            self.popup = Some(Popup::confirm(format!("{} · {} ?", tr(a.1), name)));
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
                    self.reset()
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
    fn dimensions(&self) -> (u16, u16) {
        if self.action.is_some() {
            return (62, 8);
        }
        if let Some(id) = &self.target {
            (60, M::actions(id).len().max(1) as u16 + 5)
        } else {
            (76, self.rows.len().clamp(6, 17) as u16 + 5)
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
                self.reset();
                self.run("list");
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
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        if self.work.is_some() {
            return;
        }
        if self.report.is_some() {
            match e.kind {
                MouseEventKind::ScrollDown => self.input(Down),
                MouseEventKind::ScrollUp => self.input(Up),
                MouseEventKind::Down(_) if e.row <= r.y + 1 => self.input(Esc),
                _ => {}
            }
            return;
        }
        if self.editing() {
            if matches!(e.kind, MouseEventKind::Down(_)) {
                self.input(if e.row == r.y { Esc } else { Enter });
                if self.action.is_none()
                    && self
                        .target
                        .as_deref()
                        .is_some_and(|id| M::direct(id).is_some())
                {
                    self.reset()
                }
            }
            return;
        }
        let header = if self.target.is_some() {
            Esc
        } else {
            match e.column.saturating_sub(r.x) {
                0..=4 => Char('r'),
                5..=9 if M::extra().is_some() => Char('+'),
                _ => Char('/'),
            }
        };
        if let Some(k) = self.list.click(e, r, header, Enter) {
            self.input(k)
        }
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, s: &Status) {
        self.render(f, r, s)
    }
}
mod render;
#[cfg(test)]
mod tests;
