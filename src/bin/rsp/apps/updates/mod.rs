mod draw;
#[cfg(test)]
mod tests;
mod work;
use crate::{
    core::{
        commands::CommandWindow,
        metrics::Status,
        operations::Operation,
        preferences::{accent, tr},
        program::*,
        report::Report,
    },
    plugins::{
        notifications::{Level, Notification},
        popup::Popup,
        progress::Progress,
    },
};
use crossterm::event::{KeyCode::*, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::prelude::*;
use std::sync::mpsc::{Receiver, TryRecvError};
use work::{Event, State, Task};

pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Updates::new()))
}
struct Updates {
    state: State,
    job: Option<Receiver<Event>>,
    phase: &'static str,
    progress: Progress,
    popup: Option<Popup>,
    advanced: Option<CommandWindow>,
    report: Option<Report>,
    restart: bool,
    installing: bool,
    selected: usize,
    buttons: Vec<(Rect, usize)>,
}
impl Updates {
    fn new() -> Self {
        Self::with_job(Task::Inspect.spawn())
    }
    fn with_job(rx: Receiver<Event>) -> Self {
        Self {
            state: State::Checking,
            job: Some(rx),
            phase: "upgrade.checking",
            progress: Progress::default(),
            popup: None,
            advanced: None,
            report: None,
            restart: false,
            installing: false,
            selected: 0,
            buttons: vec![],
        }
    }
    fn start(&mut self, task: Task) {
        self.installing = matches!(task, Task::Install(_) | Task::Apply(_));
        self.job = Some(task.spawn());
        self.progress = Progress::default();
        self.phase = "upgrade.checking";
        self.selected = 0;
        self.buttons.clear();
        self.state = State::Checking;
    }
    fn activate(&mut self, index: usize) {
        if self.job.is_some() {
            return;
        }
        match index {
            0 => match &self.state {
                State::Available(_) | State::Ready(_) => {
                    self.popup = Some(Popup::confirm(tr("upgrade.ask")))
                }
                State::Pending => self.start(Task::Confirm),
                State::Reload => self.restart = true,
                State::AdvancedOnly => self.activate(2),
                _ => self.start(Task::Inspect),
            },
            1 => {
                if let State::Available(r) = &self.state {
                    self.selected = 1;
                    self.report = Some(Report::inline(r.notes()))
                } else {
                    self.start(Task::Inspect)
                }
            }
            2 => {
                self.advanced = Some(CommandWindow::new(&[
                    Operation::Check,
                    Operation::History,
                    Operation::Apply,
                    Operation::Trial,
                    Operation::Confirm,
                    Operation::Rollback,
                ]))
            }
            _ => {}
        }
    }
    fn finish(&mut self, result: Result<State, String>) {
        self.job = None;
        self.restart = self.installing && matches!(result, Ok(State::Reload));
        self.installing = false;
        self.state = match result {
            Ok(State::Done) => {
                Notification::new("app.updates", Level::Success, "upgrade.done").post();
                State::Done
            }
            Ok(v) => v,
            Err(message) => {
                Notification::new("app.updates", Level::Error, "upgrade.failed").post();
                State::Error(message)
            }
        }
    }
}
impl Program for Updates {
    fn label(&self) -> &'static str {
        tr("app.updates")
    }
}
impl UiApplication for Updates {
    fn dimensions(&self) -> (u16, u16) {
        (62, 14)
    }
    fn close(&mut self) -> bool {
        !self.installing && !self.advanced.as_ref().is_some_and(|v| v.busy())
    }
    fn exclusive(&self) -> bool {
        self.popup.is_some() && self.advanced.is_none()
    }
    fn take_request(&mut self) -> Option<Request> {
        std::mem::take(&mut self.restart).then_some(Request::ReloadDesktop)
    }
    fn take_popup(&mut self) -> Option<Popup> {
        if let Some(v) = &mut self.advanced {
            return v.take_popup();
        }
        self.popup.take()
    }
    fn answer(&mut self, ok: bool) {
        if let Some(v) = &mut self.advanced {
            return v.answer(ok);
        }
        if !ok {
            return;
        }
        match &self.state {
            State::Available(r) => self.start(Task::Install(r.clone())),
            State::Ready(version) => self.start(Task::Apply(version.clone())),
            _ => {}
        }
    }
    fn busy(&self) -> bool {
        self.job.is_some() || self.advanced.as_ref().is_some_and(|v| v.busy())
    }
    fn pending(&self) -> bool {
        self.job.is_some()
            || self.advanced.as_ref().is_some_and(|v| v.pending())
            || self.report.as_ref().is_some_and(Report::animating)
    }
    fn poll(&mut self) -> Update {
        if let Some(v) = &mut self.advanced {
            return v.poll();
        }
        let mut dirty = self.report.as_mut().is_some_and(Report::tick);
        while let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(Event::Bytes(done, total)) => self.progress.set(done, total),
                Ok(Event::Phase(key)) => {
                    self.phase = key;
                    self.progress = Progress::default();
                }
                Ok(Event::Finished(result)) => self.finish(result),
                Err(TryRecvError::Disconnected) => {
                    self.finish(Err(tr("common.operation_interrupted").into()))
                }
                Err(TryRecvError::Empty) => break,
            }
            dirty = true;
        }
        if dirty || (self.job.is_some() && self.progress.tick()) {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    fn key(&mut self, k: KeyEvent, s: &Status) {
        if let Some(v) = &mut self.advanced {
            if matches!(k.code, Esc | Backspace) && v.at_menu() {
                self.advanced = None;
                self.start(Task::Inspect)
            } else {
                v.key(k, s)
            }
            return;
        }
        if let Some(v) = &mut self.report {
            if matches!(k.code, Esc | Backspace | Enter | Left | Tab | Char('n')) {
                self.report = None
            } else {
                v.scroll(k.code)
            }
            return;
        }
        if self.job.is_some() {
            return;
        }
        match k.code {
            Enter => self.activate(self.selected),
            Char('a') => self.activate(2),
            Char('r') => self.start(Task::Inspect),
            Char('n') if matches!(self.state, State::Available(_)) => self.activate(1),
            Tab | Down | Right | Up | Left | BackTab => {
                let order = self.actions();
                let i = order.iter().position(|&v| v == self.selected).unwrap_or(0);
                let step = if matches!(k.code, Tab | Down | Right) {
                    1
                } else {
                    order.len() - 1
                };
                self.selected = order[(i + step) % order.len()];
            }
            _ => {}
        }
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, s: &Status) {
        let click = e.kind == MouseEventKind::Down(MouseButton::Left);
        if let Some(v) = &mut self.advanced {
            if click && e.row == r.y && v.at_menu() {
                self.advanced = None;
                self.start(Task::Inspect)
            } else {
                v.mouse(e, r, s)
            }
            return;
        }
        if let Some(v) = &mut self.report {
            if click
                && self
                    .buttons
                    .iter()
                    .any(|(rect, _)| rect.contains((e.column, e.row).into()))
            {
                self.report = None
            } else if e.kind == MouseEventKind::ScrollUp {
                v.scroll(Up)
            } else if e.kind == MouseEventKind::ScrollDown {
                v.scroll(Down)
            } else if click && e.row + 1 == r.bottom() {
                v.scroll(if e.column < r.x + r.width / 2 {
                    PageUp
                } else {
                    PageDown
                })
            }
            return;
        }
        if let Some(&(_, i)) = self
            .buttons
            .iter()
            .find(|(r, _)| r.contains((e.column, e.row).into()))
        {
            self.selected = i;
            if click {
                self.activate(i)
            }
        }
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, s: &Status) {
        self.render(f, r, s)
    }
}
