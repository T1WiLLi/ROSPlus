use crate::core::ui;
mod pty;
use crate::core::{metrics::Status, preferences::tr, program::*};
use crossterm::event::{KeyEvent, MouseEvent, MouseEventKind};
use pty::Pty;
use ratatui::prelude::*;
struct Terminal {
    pty: Pty,
    controls: ui::Controls<i32>,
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
        controls: Default::default(),
        focused: true,
        editor: true,
    }))
}
pub fn console(id: &str) -> crate::plugins::Launch {
    Ok(Box::new(Terminal {
        pty: Pty::spawn(80, 24, crate::projects::delivery::console(id))?,
        controls: Default::default(),
        focused: true,
        editor: false,
    }))
}
pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Terminal {
        pty: Pty::new(80, 24)?,
        controls: Default::default(),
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
        (82, if self.editor { 26 } else { 27 })
    }
    fn editing(&self) -> bool {
        true
    }
    fn set_focus(&mut self, focused: bool) {
        self.focused = focused
    }
    fn selectable(&self, r: Rect, y: u16) -> bool {
        self.editor || r.height < 9 || r.width < 36 || y + 1 != r.bottom()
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
        if let Some(delta) = self.controls.click(e) {
            self.pty.scroll(delta);
            return;
        }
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
        self.controls.clear();
        if self.editor || r.height < 9 || r.width < 36 {
            return self.pty.draw(f, r, self.focused);
        }
        let [body, foot] = ui::column(r, [Constraint::Fill(1), Constraint::Length(1)], 0);
        self.pty.draw(f, body, self.focused);
        let [info, up, down, live] = ui::flex(
            foot,
            [
                Constraint::Fill(1),
                Constraint::Length(4),
                Constraint::Length(4),
                Constraint::Length(13),
            ],
            1,
        );
        let offset = self.pty.offset();
        let caption = if offset == 0 {
            format!(" >_  {} × {}", body.width, body.height)
        } else {
            format!(" ↑  {offset}  {}", tr("ui.history"))
        };
        f.render_widget(
            ratatui::widgets::Paragraph::new(caption)
                .fg(crate::core::preferences::MUTED)
                .bg(ui::SURFACE),
            info,
        );
        let step = i32::from(body.height) - 1;
        self.controls.button(f, up, step, "▲", false);
        self.controls.button(f, down, -step, "▼", false);
        self.controls
            .button(f, live, -i32::MAX, tr("ui.live"), offset == 0);
        ui::hot(live, tr("ui.jump"));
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
