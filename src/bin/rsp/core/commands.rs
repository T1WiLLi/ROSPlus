use crate::core::{
    metrics::Status,
    operations::Operation,
    preferences::{accent, tr},
    program::*,
    report::Report,
};
use crate::plugins::popup::Popup;
use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{prelude::*, widgets::*};
use std::sync::mpsc::{self, Receiver, TryRecvError};
mod inline;
const BAR: Color = Color::Rgb(49, 50, 68);
const WARN: Color = Color::Rgb(243, 139, 168);
fn row(r: Rect, y: u16) -> Rect {
    Rect::new(r.x, r.y + y, r.width, 1)
}
fn bar(f: &mut Frame, area: Rect, label: &str) {
    f.render_widget(Paragraph::new(label).bg(BAR).fg(accent()).bold(), area)
}

fn stride(ops: &[Operation], r: Rect) -> usize {
    if ops == super::operations::MAINTENANCE
        && r.height as usize >= ops.len() * 2 + 3
        && r.width >= 42
    {
        2
    } else {
        1
    }
}
enum Page {
    Menu,
    Confirm,
    Running(Receiver<Result<Vec<String>, String>>),
    Result(Report),
}
/// A shortcut opens one command directly. A menu presents several actions.
pub struct CommandWindow {
    progress: crate::plugins::progress::Progress,
    ops: &'static [Operation],
    selected: usize,
    first: usize,
    hits: Vec<(Rect, usize)>,
    page: Page,
    direct: bool,
    popup: Option<Popup>,
}
impl CommandWindow {
    pub fn menu(ops: &'static [Operation]) -> Box<dyn UiApplication> {
        Box::new(Self::new(ops))
    }
    pub fn shortcut(op: &'static Operation) -> Box<dyn UiApplication> {
        let mut app = Self::new(std::slice::from_ref(op));
        app.direct = true;
        app.activate();
        Box::new(app)
    }
    pub(crate) fn at_menu(&self) -> bool {
        matches!(self.page, Page::Menu)
    }
    pub(crate) fn new(ops: &'static [Operation]) -> Self {
        assert!(!ops.is_empty());
        Self {
            progress: Default::default(),
            ops,
            selected: 0,
            first: 0,
            hits: vec![],
            page: Page::Menu,
            direct: false,
            popup: None,
        }
    }
    fn active(&self) -> Operation {
        self.ops[self.selected]
    }
    fn activate(&mut self) {
        if self.active().needs_confirmation() {
            self.popup = Some(Popup::confirm(format!(
                "{}  {}",
                self.active().label(),
                tr("common.confirm_operation")
            )));
            self.page = Page::Confirm
        } else {
            self.run()
        }
    }
    fn run(&mut self) {
        let op = self.active();
        let (tx, rx) = mpsc::channel();
        self.page = Page::Running(rx);
        self.progress = Default::default();
        if !super::workers::submit(move || {
            let _ = tx.send(match op {
                Operation::Notes | Operation::Download => {
                    crate::releases::query(op == Operation::Download)
                }
                _ => op.output(),
            });
        }) {
            self.page = Page::Menu;
            self.popup = Some(Popup::error(tr("jobs.busy")));
        }
    }
    fn input(&mut self, k: KeyCode) {
        use KeyCode::*;
        match &mut self.page {
            Page::Confirm => {}
            Page::Running(_) => {}
            Page::Result(report) => match k {
                Enter | Tab | Esc | Left | Backspace if !self.direct => self.page = Page::Menu,
                Char('r') if self.direct => self.activate(),
                _ => report.scroll(k),
            },
            Page::Menu => match k {
                Up => self.selected = self.selected.saturating_sub(1),
                Down => self.selected = (self.selected + 1).min(self.ops.len() - 1),
                Home => self.selected = 0,
                End => self.selected = self.ops.len() - 1,
                Enter => self.activate(),
                _ => {}
            },
        }
    }
}

impl Program for CommandWindow {
    fn label(&self) -> &'static str {
        if self.direct {
            self.active().label()
        } else {
            if self.active().system() {
                tr("app.updates")
            } else {
                tr("common.system_tools")
            }
        }
    }
}
impl UiApplication for CommandWindow {
    fn dimensions(&self) -> (u16, u16) {
        match &self.page {
            Page::Result(report) if self.direct => report.dimensions(),
            _ if self.ops == super::operations::MAINTENANCE => (62, 15),
            _ if self.direct => (78, 19),
            _ => (
                (self
                    .ops
                    .iter()
                    .map(|op| Line::from(op.label()).width())
                    .max()
                    .unwrap_or_default()
                    + 7)
                .max(36) as u16,
                self.ops.len().max(2) as u16 + 5,
            ),
        }
    }
    fn preferred(&mut self, width: u16) -> (u16, u16) {
        if let (true, Page::Result(report)) = (self.direct, &mut self.page) {
            report.preferred(width)
        } else {
            self.dimensions()
        }
    }
    fn take_popup(&mut self) -> Option<Popup> {
        self.popup.take()
    }
    fn answer(&mut self, accepted: bool) {
        if matches!(self.page, Page::Confirm) {
            if accepted {
                self.run()
            } else {
                self.page = Page::Menu
            }
        }
    }
    fn busy(&self) -> bool {
        matches!(self.page, Page::Running(_))
    }
    fn pending(&self) -> bool {
        self.busy() || matches!(&self.page, Page::Result(v) if v.animating())
    }
    fn poll(&mut self) -> Update {
        if let Page::Result(report) = &mut self.page {
            return if report.tick() {
                Update::Redraw
            } else {
                Update::Idle
            };
        }
        let Page::Running(rx) = &self.page else {
            return Update::Idle;
        };
        let lines = match rx.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => {
                return if self.progress.tick() {
                    Update::Redraw
                } else {
                    Update::Idle
                }
            }
            Err(_) => Err(tr("common.operation_interrupted").into()),
        };
        if self.active() == Operation::Download && lines.is_err() {
            use crate::plugins::notifications::{Level, Notification};
            Notification::new("app.updates", Level::Error, "release.error").post();
        }
        let lines = lines.unwrap_or_else(|detail| {
            self.popup = Some(Popup::error(format!(
                "{} · {}",
                self.active().label(),
                tr("error.command")
            )));
            vec![tr("error.command").into(), detail]
        });
        self.page = Page::Result(if self.direct {
            Report::new(lines)
        } else {
            Report::inline(lines)
        });
        Update::Redraw
    }
    fn editing(&self) -> bool {
        matches!(self.page, Page::Confirm)
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        self.input(k.code)
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        use KeyCode::*;
        if !r.contains((e.column, e.row).into()) || r.height < 4 {
            return;
        }
        let (x, y) = (e.column - r.x, e.row - r.y);
        match e.kind {
            MouseEventKind::ScrollUp => self.input(Up),
            MouseEventKind::ScrollDown => self.input(Down),
            MouseEventKind::Down(MouseButton::Left) => match self.page {
                Page::Result(_) if !self.direct => {
                    if let Some(&(_, index)) = self
                        .hits
                        .iter()
                        .find(|(area, _)| area.contains((e.column, e.row).into()))
                    {
                        self.page = Page::Menu;
                        if index != self.selected {
                            self.selected = index;
                            self.activate();
                        }
                    }
                }
                Page::Result(_) if y == 0 => self.input(if self.direct { Char('r') } else { Esc }),
                Page::Result(_) if y == r.height - 1 => {
                    self.input(if x < r.width / 2 { PageUp } else { PageDown })
                }
                Page::Menu if y >= 2 && y < r.height - 1 => {
                    let i = self.first + (y as usize - 2) / stride(self.ops, r);
                    if i < self.ops.len() {
                        self.selected = i;
                        self.activate()
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, _: &Status) {
        if r.height < 4 || r.width < 6 {
            return;
        }
        self.hits.clear();
        if !self.direct && matches!(self.page, Page::Result(_) | Page::Running(_)) {
            return self.expanded(f, r);
        }
        let op = self.active();
        let footer = row(r, r.height - 1);
        match &mut self.page {
            Page::Menu => {
                bar(f, row(r, 0), self.label());
                f.render_widget(Paragraph::new(tr("common.enter_open")), row(r, 1));
                let step = stride(self.ops, r);
                let page = (r.height - 3) as usize / step;
                self.first = self
                    .first
                    .min(self.selected)
                    .max((self.selected + 1).saturating_sub(page));
                for (i, item) in self.ops.iter().enumerate().skip(self.first).take(page) {
                    let mut line = Paragraph::new(format!(
                        " {}  {}",
                        match item {
                            Operation::Doctor => "◉",
                            Operation::Logs => "≡",
                            Operation::Repair => "✚",
                            Operation::Reboot => "↻",
                            Operation::Poweroff => "⏻",
                            _ if item.needs_confirmation() => "!",
                            _ => "›",
                        },
                        item.label()
                    ));
                    if i == self.selected {
                        line = line.bg(BAR).bold()
                    }
                    if item.needs_confirmation() {
                        line = line.fg(WARN)
                    }
                    let y = 2 + ((i - self.first) * step) as u16;
                    f.render_widget(line, row(r, y));
                    if step == 2 {
                        let key = match item {
                            Operation::Doctor => "tools.doctor",
                            Operation::Logs => "tools.logs",
                            Operation::Repair => "tools.repair",
                            Operation::Reboot => "tools.reboot",
                            _ => "tools.off",
                        };
                        let mut note = Paragraph::new(format!("    {}", tr(key)))
                            .fg(super::preferences::MUTED);
                        if i == self.selected {
                            note = note.bg(BAR);
                        }
                        f.render_widget(note, row(r, y + 1));
                    }
                }
                bar(
                    f,
                    footer,
                    &format!(" {} / {}", self.selected + 1, self.ops.len()),
                )
            }
            Page::Confirm => {}
            Page::Running(_) => {
                bar(f, row(r, 0), &format!(" {}…", op.label()));
                self.progress.draw(f, row(r, 2));
                f.render_widget(
                    Paragraph::new(tr("jobs.hint")).fg(super::preferences::MUTED),
                    footer,
                );
            }
            Page::Result(report) => {
                let (title, hint) = if self.direct {
                    (format!(" ↻  {} [r]", op.label()), tr("common.refresh"))
                } else {
                    (format!(" ‹  {}", op.label()), tr("common.back"))
                };
                report.draw(f, r, &title, hint)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maintenance_requires_confirmation() {
        for op in [Operation::Reboot, Operation::Repair, Operation::Poweroff] {
            let mut app = CommandWindow::new(match op {
                Operation::Repair => &[Operation::Repair],
                Operation::Reboot => &[Operation::Reboot],
                _ => &[Operation::Poweroff],
            });
            app.input(KeyCode::Enter);
            assert!(matches!(app.page, Page::Confirm));
            assert!(app.take_popup().is_some());
            app.answer(false);
            assert!(matches!(app.page, Page::Menu));
        }
    }
    #[test]
    fn diagnostic_result_and_back() {
        let mut app = CommandWindow::new(crate::core::operations::MAINTENANCE);
        let initial = app.dimensions();
        let (tx, rx) = mpsc::channel();
        app.page = Page::Running(rx);
        tx.send(Ok(vec!["x".repeat(84); 16])).unwrap();
        assert!(matches!(app.poll(), Update::Redraw));
        assert_eq!(app.preferred(100), initial);
        assert_eq!(app.preferred(70), initial);
        for (w, h) in [(10, 4), (62, 15)] {
            let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            t.draw(|f| app.draw(f, f.area(), &Status::default()))
                .unwrap();
            assert!(t
                .backend()
                .buffer()
                .content
                .iter()
                .any(|c| c.symbol() == "▾"));
        }
        app.input(KeyCode::Esc);
        assert_eq!(app.dimensions(), initial)
    }
}
