use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    Frame,
};
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    process::{Child, Command, Stdio},
    ptr,
};

const HISTORY: usize = 1000;
const INPUT_LIMIT: usize = 256 * 1024;

pub struct Pty {
    master: File,
    child: Child,
    parser: vt100::Parser,
    pending: VecDeque<u8>,
    dirty: bool,
}

fn size(cols: u16, rows: u16) -> libc::winsize {
    libc::winsize {
        ws_col: cols.clamp(2, 512),
        ws_row: rows.clamp(2, 256),
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

impl Pty {
    pub fn new(cols: u16, rows: u16) -> io::Result<Self> {
        let mut shell = Command::new("/bin/bash");
        shell.args(["--noprofile", "-i"]);
        if let Some(home) = std::env::var_os("HOME") {
            shell.current_dir(&home);
            if let Some(path) = std::env::var_os("PATH") {
                let local = std::path::PathBuf::from(home).join(".local/bin");
                if let Ok(p) = std::env::join_paths(std::env::split_paths(&path).chain([local])) {
                    shell.env("PATH", p);
                }
            }
        }
        Self::spawn(cols, rows, shell)
    }
    pub fn spawn(cols: u16, rows: u16, mut child: Command) -> io::Result<Self> {
        let ws = size(cols, rows);
        let (mut m, mut s) = (-1, -1);
        // openpty hands ownership of both descriptors to the caller.
        let (master, slave) = unsafe {
            if libc::openpty(&mut m, &mut s, ptr::null_mut(), ptr::null(), &ws) < 0 {
                return Err(io::Error::last_os_error());
            }
            (File::from_raw_fd(m), File::from_raw_fd(s))
        };
        unsafe {
            if libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC) < 0
                || libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC) < 0
                || libc::fcntl(m, libc::F_SETFL, libc::O_NONBLOCK) < 0
            {
                return Err(io::Error::last_os_error());
            }
        }

        child
            .env("SHELL", "/bin/bash")
            .env("ROSPLUS_TERMINAL", "1")
            .env("TERM", "xterm-256color")
            .env_remove("LINES")
            .env_remove("COLUMNS")
            .env_remove("SSH_TTY")
            .stdin(slave.try_clone()?)
            .stdout(slave.try_clone()?)
            .stderr(Stdio::from(slave));
        // Stdio is already mapped at this point. Give the child its own controlling
        // terminal so job-control signals cannot target the dashboard.
        unsafe {
            child.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Ok(Self {
            master,
            child: child.spawn()?,
            parser: vt100::Parser::new(ws.ws_row, ws.ws_col, HISTORY),
            pending: VecDeque::new(),
            dirty: true,
        })
    }

    fn flush_input(&mut self) {
        while !self.pending.is_empty() {
            match self.master.write(self.pending.as_slices().0) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    self.pending.drain(..n);
                }
            }
        }
    }

    fn send(&mut self, bytes: &[u8]) {
        if self.pending.len() + bytes.len() <= INPUT_LIMIT {
            self.dirty |= self.parser.screen().scrollback() != 0;
            self.parser.set_scrollback(0);
            self.pending.extend(bytes);
            self.flush_input();
        }
    }

    pub fn poll(&mut self) -> bool {
        self.flush_input();
        // Bound each frame's work even for continuous producers like yes.
        let mut buf = [0; 8192];
        for _ in 0..16 {
            match self.master.read(&mut buf) {
                Ok(0) => return false,
                Ok(n) => {
                    self.parser.process(&buf[..n]);
                    self.dirty = true;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
        }
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn offset(&self) -> usize {
        self.parser.screen().scrollback()
    }
    pub fn scroll(&mut self, delta: i32) {
        self.dirty = true;
        let offset = self
            .parser
            .screen()
            .scrollback()
            .saturating_add_signed(delta as isize);
        self.parser.set_scrollback(offset.min(HISTORY));
    }

    pub fn paste(&mut self, text: &str) {
        if text.len() > INPUT_LIMIT {
            return;
        }
        let clean = text.replace(['\x1b', '\0'], "");
        if self.parser.screen().bracketed_paste() {
            self.send(format!("\x1b[200~{clean}\x1b[201~").as_bytes());
        } else {
            self.send(clean.replace("\r\n", "\n").replace('\n', "\r").as_bytes());
        }
    }

    pub fn key(&mut self, key: KeyEvent) {
        use KeyCode::*;
        if key.kind == KeyEventKind::Release {
            return;
        }
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let modifier = 1 + shift as u8 + 2 * alt as u8 + 4 * ctrl as u8;
        let mut bytes = Vec::new();
        if alt && matches!(key.code, Char(_) | Enter | Backspace | Tab | Esc) {
            bytes.push(27);
        }
        match key.code {
            Char(c) if ctrl && c.is_ascii() => bytes.push(match c {
                ' ' | '2' => 0,
                '3'..='7' => c as u8 - b'3' + 27,
                '?' | '8' => 127,
                _ => c as u8 & 31,
            }),
            Char(c) => bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Enter => bytes.push(13),
            Backspace => bytes.push(if ctrl { 8 } else { 127 }),
            Esc => bytes.push(27),
            Tab => bytes.push(9),
            BackTab => bytes.extend_from_slice(b"\x1b[Z"),
            Up | Down | Right | Left | Home | End | F(1..=4) => {
                let suffix = match key.code {
                    Up => 'A',
                    Down => 'B',
                    Right => 'C',
                    Left => 'D',
                    Home => 'H',
                    End => 'F',
                    F(n) => (b'P' + n - 1) as char,
                    _ => unreachable!(),
                };
                let prefix = if modifier != 1 {
                    format!("[1;{modifier}")
                } else if matches!(key.code, F(_)) || self.parser.screen().application_cursor() {
                    "O".into()
                } else {
                    "[".into()
                };
                bytes.extend(format!("\x1b{prefix}{suffix}").bytes());
            }
            Insert | Delete | PageUp | PageDown | F(5..=12) => {
                let n = match key.code {
                    Insert => 2,
                    Delete => 3,
                    PageUp => 5,
                    PageDown => 6,
                    F(n) => [15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)],
                    _ => unreachable!(),
                };
                if modifier == 1 {
                    bytes.extend(format!("\x1b[{n}~").bytes());
                } else {
                    bytes.extend(format!("\x1b[{n};{modifier}~").bytes());
                }
            }
            _ => return,
        }
        self.send(&bytes);
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn selection(&self, (x, y): (u16, u16), (xx, yy): (u16, u16)) -> String {
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        let (top, left) = (y, x).min((yy, xx));
        let (bottom, right) = (y, x).max((yy, xx));
        let mut text = String::new();
        for row in top..=bottom.min(rows - 1) {
            let start = if row == top { left } else { 0 };
            let end = if row == bottom {
                right.min(cols - 1)
            } else {
                cols - 1
            };
            let mut line = String::new();
            for col in start..=end {
                if let Some(cell) = screen.cell(row, col) {
                    if cell.has_contents() {
                        line.push_str(&cell.contents());
                    } else if !cell.is_wide_continuation() {
                        line.push(' ');
                    }
                }
            }
            text.push_str(line.trim_end_matches(' '));
            if row < bottom && !screen.row_wrapped(row) {
                text.push('\n');
            }
        }
        text
    }

    pub fn draw(&mut self, f: &mut Frame, r: Rect, focused: bool) {
        if r.is_empty() {
            return;
        }
        let ws = size(r.width, r.height);
        if self.parser.screen().size() != (ws.ws_row, ws.ws_col) {
            self.parser.set_scrollback(0);
            self.parser.set_size(ws.ws_row, ws.ws_col);
            unsafe {
                libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &ws);
            }
        }
        let screen = self.parser.screen();
        let buf = f.buffer_mut();
        for y in 0..r.height.min(ws.ws_row) {
            for x in 0..r.width.min(ws.ws_col) {
                let Some(src) = screen.cell(y, x) else {
                    continue;
                };
                let dst = &mut buf[(r.x + x, r.y + y)];
                dst.reset();
                let mut style = Style::default()
                    .fg(color(src.fgcolor(), Color::Rgb(205, 214, 244)))
                    .bg(color(src.bgcolor(), Color::Rgb(30, 30, 46)));
                for (enabled, flag) in [
                    (src.bold(), Modifier::BOLD),
                    (src.italic(), Modifier::ITALIC),
                    (src.underline(), Modifier::UNDERLINED),
                    (src.inverse(), Modifier::REVERSED),
                ] {
                    if enabled {
                        style = style.add_modifier(flag);
                    }
                }
                dst.set_style(style);
                // Render parsed glyphs only. Never forward escape sequences
                // or terminal side effects (titles, clipboard requests).
                if src.has_contents() && (!src.is_wide() || x + 1 < r.width.min(ws.ws_col)) {
                    let glyph = src.contents();
                    if !glyph.chars().any(char::is_control) {
                        dst.set_symbol(&glyph);
                    }
                }
            }
        }
        if focused && !screen.hide_cursor() && screen.scrollback() == 0 {
            let (row, col) = screen.cursor_position();
            f.set_cursor_position((r.x + col.min(r.width - 1), r.y + row.min(r.height - 1)));
        }
    }
}

fn color(c: vt100::Color, default: Color) -> Color {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => Color::Indexed(i),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(None)) {
            return;
        }
        let shell = self.child.id() as libc::pid_t;
        unsafe {
            let foreground = libc::tcgetpgrp(self.master.as_raw_fd());
            if foreground > 1 && foreground != shell {
                libc::kill(-foreground, libc::SIGHUP);
                libc::kill(-foreground, libc::SIGCONT);
            }
            libc::kill(-shell, libc::SIGHUP);
            libc::kill(-shell, libc::SIGCONT);
        }
        // Allow Bash to hang up its own background jobs before reaping it.
        for _ in 0..10 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
