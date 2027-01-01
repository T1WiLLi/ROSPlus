//! Capabilities shared by CLI programs and desktop applications.
use super::metrics::{safe, Status};
use crossterm::event::{KeyEvent, MouseEvent};
use ratatui::prelude::*;
use std::process::Command;
pub trait Program {
    fn label(&self) -> &'static str;
}
pub trait CliApplication: Program {
    fn command(&self) -> Command;
    fn output(&self) -> Result<Vec<String>, String> {
        match self.command().output() {
            Ok(o) => {
                let mut lines = vec![];
                if !o.status.success() {
                    return Err(safe(&String::from_utf8_lossy(&o.stderr)));
                }
                for part in [o.stdout, o.stderr] {
                    lines.extend(String::from_utf8_lossy(&part).lines().take(100).map(safe));
                }
                if lines.is_empty() {
                    lines.push("OK".into())
                }
                Ok(lines)
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

/// The desktop owns positioning, borders and focus. Draw only in the supplied body.
pub trait UiApplication: Program {
    /// A desktop replacement must never dispose of unrelated open windows.
    fn exclusive(&self) -> bool {
        false
    }
    fn take_request(&mut self) -> Option<Request> {
        None
    }
    fn context_menu(&self) -> bool {
        false
    }
    fn close(&mut self) -> bool {
        true
    }
    fn take_popup(&mut self) -> Option<crate::plugins::popup::Popup> {
        None
    }
    fn answer(&mut self, _accepted: bool) {}
    fn set_focus(&mut self, _focused: bool) {}
    fn selectable(&self, _area: Rect, _row: u16) -> bool {
        false
    }
    fn selection(&self, _start: (u16, u16), _end: (u16, u16)) -> String {
        String::new()
    }
    /// Preferred outer size in terminal cells, including the border.
    fn dimensions(&self) -> (u16, u16);
    fn preferred(&mut self, _available_width: u16) -> (u16, u16) {
        self.dimensions()
    }
    fn draw(&mut self, f: &mut Frame, body: Rect, status: &Status);
    fn key(&mut self, _key: KeyEvent, _status: &Status) {}
    fn mouse(&mut self, _event: MouseEvent, _body: Rect, _status: &Status) {}
    fn paste(&mut self, _text: &str) {}
    fn editing(&self) -> bool {
        false
    }
    fn busy(&self) -> bool {
        false
    }
    fn pending(&self) -> bool {
        false
    }
    fn poll(&mut self) -> Update {
        Update::Idle
    }
}
pub enum Request {
    ReloadDesktop,
    Console(String),
    Edit(std::path::PathBuf),
    Copy(String),
}
pub enum Update {
    Close,
    Idle,
    Redraw,
    Wallpaper,
}
