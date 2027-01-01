//! Shared list, field, confirmation and asynchronous action flow.
use super::{list::ListState, metrics::Status, preferences::*, program::*, report::Report};
use crate::plugins::popup::Popup;
use crossterm::event::{
    KeyCode::{self, *},
    KeyEvent, MouseEvent, MouseEventKind,
};
use ratatui::prelude::*;
use std::sync::mpsc::{self, Receiver};
mod card;
mod live;
pub use card::Card;
use card::Hit;
pub type ResultPage = Result<Page, String>;
pub enum Page {
    Console(String),
    Edit(std::path::PathBuf),
    Rows(Vec<Item>),
    Cards(Vec<Card>),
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
    fn live(_op: &str) -> bool {
        false
    }
    fn tabs(_id: &str) -> &'static [&'static str] {
        &[]
    }
    fn section(_op: &str) -> usize {
        0
    }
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
    fn card(row: Item) -> Card {
        Card::from(row)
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
    feed: live::Feed,
    progress: crate::plugins::progress::Progress,
    started: std::time::Instant,
    operation: &'static str,
    request: Option<Request>,
    rows: Vec<Card>,
    hits: super::ui::Controls<Hit>,
    split: super::ui::SplitPane,
    columns: usize,
    nav_top: usize,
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
    section: usize,
}
pub fn launch<M: Model>() -> crate::plugins::Launch {
    let mut m = Manager::<M>::new();
    m.run("list");
    Ok(Box::new(m))
}
impl<M: Model> Manager<M> {
    fn new() -> Self {
        Self {
            feed: Default::default(),
            progress: Default::default(),
            started: std::time::Instant::now(),
            operation: "jobs.loading",
            request: None,
            rows: vec![],
            hits: Default::default(),
            split: Default::default(),
            columns: 1,
            nav_top: 0,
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
            section: 0,
        }
    }
}
impl<M: Model> Manager<M> {
    fn run(&mut self, verb: &'static str) {
        self.feed = live::Feed::default();
        self.feed.verb = M::live(verb).then_some(verb);
        if verb != "info" {
            self.stay = M::stay(verb);
        }
        let id = self.target.clone().unwrap_or_default();
        let value = std::mem::take(&mut self.value);
        let (tx, rx) = mpsc::channel();
        self.work = Some(rx);
        self.started = std::time::Instant::now();
        self.progress = Default::default();
        self.operation = if verb == "list" {
            "jobs.loading"
        } else {
            self.actions(&id)
                .into_iter()
                .chain(M::direct(&id))
                .chain(M::extra())
                .find(|a| a.0 == verb)
                .map_or("jobs.running", |a| a.1)
        };
        if !super::workers::submit(move || {
            let result = M::run(&id, verb, &value);
            let done = matches!(result, Ok(Page::Done));
            let _ = tx.send(result);
            if done {
                use crate::plugins::notifications::{Level, Notification};
                let _ =
                    Notification::new(M::TITLE, Level::Success, "notifications.completed").send();
            }
        }) {
            self.work = None;
            self.popup = Some(Popup::error(tr("jobs.busy")));
        }
    }
    fn reset(&mut self) {
        self.section = 0;
        self.report = None;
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
            .filter_map(|(i, row)| row.matches(&q).then_some(i))
            .collect();
        self.list = ListState::default()
    }
    fn choose(&mut self, a: Action) {
        self.list.notice.clear();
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
                self.selected_card()
                    .map(|c| c.title.as_str())
                    .or(self.target.as_deref())
                    .unwrap_or("")
            };
            let message = if a.0 == "web-on" {
                format!("{}? {}", tr(a.1), tr("web.warning"))
            } else if matches!(a.0, "private" | "firewall-on") {
                format!("{}? {}", tr(a.1), tr("security.warning"))
            } else {
                format!("{} · {} ?", tr(a.1), name)
            };
            self.popup = Some(Popup::confirm(message));
        }
    }
}
mod input;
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
            (92, self.actions(id).len().clamp(13, 21) as u16 + 6)
        } else {
            (
                92,
                self.rows.len().clamp(M::min_rows().max(13), 21) as u16 + 6,
            )
        }
    }
    fn busy(&self) -> bool {
        self.work.is_some()
    }
    fn pending(&self) -> bool {
        self.work.is_some() || self.report.as_ref().is_some_and(Report::animating)
    }
    fn poll(&mut self) -> Update {
        let Some(rx) = &self.work else {
            return if self.refresh_panel() || self.report.as_mut().is_some_and(Report::tick) {
                Update::Redraw
            } else {
                Update::Idle
            };
        };
        let res = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => {
                return if self.progress.tick() {
                    Update::Redraw
                } else {
                    Update::Idle
                }
            }
            _ => Err(tr("mgr.error").into()),
        };
        self.work = None;
        match res {
            Ok(Page::Console(id)) => self.request = Some(Request::Console(id)),
            Ok(Page::Edit(path)) => {
                self.request = Some(Request::Edit(path));
                if self
                    .target
                    .as_deref()
                    .is_some_and(|id| M::direct(id).is_some())
                {
                    self.reset();
                    self.run("list");
                }
            }
            Ok(Page::Rows(rows)) => self.install(rows.into_iter().map(M::card).collect()),
            Ok(Page::Cards(cards)) => self.install(cards),
            Ok(Page::Report(v)) => self.report = Some(Report::inline(v)),
            Ok(Page::Done) => {
                if !self.stay {
                    self.reset();
                }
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
            if v.chars().any(char::is_control) || self.value.len() + v.len() > 2048 {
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
        if direct && !self.busy() && k.code == Esc {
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
