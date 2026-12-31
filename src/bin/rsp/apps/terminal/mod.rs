mod pty;
use crate::core::{metrics::Status, preferences::tr, program::*};
use crossterm::event::{KeyEvent, MouseEvent, MouseEventKind};
use pty::Pty;
use ratatui::prelude::*;
struct Terminal {
    pty: Pty,
    focused: bool,
    editor: bool,
}
pub fn editor(path: &std::path::Path) -> crate::plugins::Launch {
    let mut nano = std::path::PathBuf::from("/usr/bin/nano");
    if !nano.is_file() {
        if let Some(home) = std::env::var_os("HOME") {
            nano = std::path::PathBuf::from(home).join(".local/bin/nano");
        }
    }
    let mut cmd = std::process::Command::new(nano);
    cmd.args(["--ignorercfiles", "--"]).arg(path);
    Ok(Box::new(Terminal {
        pty: Pty::spawn(80, 24, cmd)?,
        focused: true,
        editor: true,
    }))
}
pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Terminal {
        pty: Pty::new(80, 24)?,
        focused: true,
        editor: false,
    }))
}
impl Program for Terminal {
    fn label(&self) -> &'static str {
        if self.editor {
            "Nano"
        } else {
            tr("app.terminal")
        }
    }
}
impl UiApplication for Terminal {
    fn close(&mut self) -> bool {
        if self.editor {
            self.pty.key(KeyEvent::new(
                crossterm::event::KeyCode::Char('x'),
                crossterm::event::KeyModifiers::CONTROL,
            ));
            return false;
        }
        true
    }
    fn dimensions(&self) -> (u16, u16) {
        (82, 26)
    }
    fn editing(&self) -> bool {
        true
    }
    fn set_focus(&mut self, focused: bool) {
        self.focused = focused
    }
    fn selectable(&self) -> bool {
        true
    }
    fn selection(&self, start: (u16, u16), end: (u16, u16)) -> String {
        self.pty.selection(start, end)
    }
    fn pending(&self) -> bool {
        true
    }
    fn poll(&mut self) -> Update {
        if !self.pty.poll() {
            Update::Close
        } else if self.pty.take_dirty() {
            Update::Redraw
        } else {
            Update::Idle
        }
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        self.pty.key(k)
    }
    fn mouse(&mut self, e: MouseEvent, _: Rect, _: &Status) {
        match e.kind {
            MouseEventKind::ScrollUp => self.pty.scroll(3),
            MouseEventKind::ScrollDown => self.pty.scroll(-3),
            _ => {}
        }
    }
    fn paste(&mut self, v: &str) {
        self.pty.paste(v)
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, _: &Status) {
        self.pty.draw(f, r, self.focused)
    }
}
#[cfg(test)]
mod tests {
    use super::Pty;
    use crossterm::event::{KeyCode::Enter, KeyEvent, KeyModifiers};
    use std::time::{Duration, Instant};
    #[test]
    fn bash_roundtrip() {
        let mut term = Pty::new(80, 24).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        term.paste("printf 'ROS%s\\n' PLUS");
        term.key(KeyEvent::new(Enter, KeyModifiers::NONE));
        loop {
            assert!(term.poll());
            if term.selection((0, 0), (79, 23)).contains("ROSPLUS") {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(15));
        }
        term.paste("exit");
        term.key(KeyEvent::new(Enter, KeyModifiers::NONE));
        while term.poll() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}
