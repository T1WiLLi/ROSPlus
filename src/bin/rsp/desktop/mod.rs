use windows::Win;
// Session state and event loop. Each child module owns one desktop behavior.
mod inbox;
#[cfg(test)]
mod inbox_tests;
mod keyboard;
mod menus;
mod notifications;
mod pointer;
mod render;
mod session;
mod sixel;
mod taskbar;
mod wallpaper;
mod windows;
use crate::{
    core::{
        metrics::{Meter, Status},
        operations::Operation,
        preferences as apps,
        program::{UiApplication, Update},
    },
    plugins::APPS,
};
use crossterm::{
    event::{self, KeyCode::*, *},
    execute,
    terminal::*,
};
#[cfg(test)]
use pointer::snap_target;
use ratatui::{prelude::*, widgets::*};
use std::{
    io::{self, stdout},
    time::{Duration, Instant},
};
use taskbar::profile;
use wallpaper::wallpaper;
const INK: Color = Color::Rgb(17, 17, 27);
#[cfg(test)]
mod desktop_tests;
const FACE: Color = Color::Rgb(30, 30, 46);
const HI: Color = Color::Rgb(62, 62, 88);
const TEXT: Color = Color::Rgb(218, 221, 249);
const DIM: Color = Color::Rgb(158, 162, 193);
const PINK: Color = Color::Rgb(243, 139, 168);
const GREEN: Color = Color::Rgb(166, 227, 161);
const BLUE: Color = Color::Rgb(137, 180, 250);
const TEAL: Color = Color::Rgb(148, 226, 213);
use crate::core::preferences::tr;
fn name(i: usize) -> &'static str {
    tr(APPS[i].title)
}
fn inside(r: Rect, x: u16, y: u16) -> bool {
    r.contains(Position::new(x, y))
}
fn fill(f: &mut Frame, r: Rect, color: Color) {
    f.render_widget(ratatui::widgets::Clear, r);
    f.render_widget(Block::new().bg(color).fg(TEXT), r)
}
fn text(f: &mut Frame, x: u16, y: u16, msg: &str, style: Style) {
    if y < f.area().height && x < f.area().width {
        let w = f.area().width - x;
        f.buffer_mut().set_stringn(x, y, msg, w as usize, style);
    }
}
fn fg(c: Color) -> Style {
    Style::new().fg(c)
}
fn center(f: &mut Frame, r: Rect, s: &str, c: Color) {
    f.render_widget(Paragraph::new(s).centered().fg(c).bold(), r)
}
// Desktop glyphs only cover their own cells. Preserve both halves of image pixels in gaps.
fn icon_line(f: &mut Frame, r: Rect, label: &str, color: Color, hot: bool) {
    let start = r.x + r.width.saturating_sub(label.chars().count() as u16) / 2;
    let ink = if hot { Color::White } else { color };
    for (i, ch) in label.chars().take(r.width as usize).enumerate() {
        if ch == ' ' {
            continue;
        }
        let cell = &mut f.buffer_mut()[(start + i as u16, r.y)];
        cell.set_char(ch)
            .set_fg(ink)
            .set_style(Style::default().bold());
    }
}
fn bounded(mut r: Rect, a: Rect) -> Rect {
    r.width = r.width.min(a.width);
    r.height = r.height.min(a.height);
    r.x = r.x.clamp(a.x, a.right() - r.width);
    r.y = r.y.clamp(a.y, a.bottom() - r.height);
    r
}
fn inner(r: Rect) -> Rect {
    r.inner(Margin::new(1, 1))
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cmd {
    Notify(inbox::Action),
    Item(usize, usize),
    Open(usize),
    Task(usize),
    Focus(usize),
    Hide(usize),
    Close(usize),
    Zoom(usize),
    Fit(usize),
    Start,
    Search,
    Calendar,
    Prev,
    Next,
    Today,
    Power,
    Quit,
    Tiles,
    Desktop,
    Help,
    Mouse,
    Cancel,
}
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Notifications,
    Start,
    Search,
    Calendar,
    Context(usize, u16, u16),
    Help,
    Quit,
    Power,
}
#[derive(Clone, Copy)]
enum Drag {
    Move(usize, u16, u16, u16),
    Item(usize, usize, u16, u16, u16, u16),
    Size(usize),
    Select(usize, (u16, u16), (u16, u16)),
}
struct Desk {
    center: inbox::Center,
    updates: notifications::Updates,
    wins: Vec<Win>,
    next: usize,
    menu: Option<Menu>,
    modal: Option<(usize, crate::plugins::popup::Popup)>,
    buttons: Vec<(Rect, Cmd)>,
    hover: Option<(u16, u16)>,
    drag: Option<Drag>,
    last_click: Option<(usize, Instant)>,
    selected: usize,
    keyboard: bool,
    query: String,
    profile: Vec<String>,
    preview: Option<Rect>,
    positions: [Option<(u16, u16)>; 32],
    wall_key: (apps::Wallpaper, u8),
    month: i32,
    clip: String,
    notice: String,
    mouse: bool,
    history: Vec<u64>,
    wall: Option<Buffer>,
    cell_pixels: Option<(usize, usize)>,
    picture: Option<sixel::Picture>,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            updates: Default::default(),
            center: Default::default(),
            wins: vec![],
            next: 1,
            menu: None,
            modal: None,
            buttons: vec![],
            hover: None,
            drag: None,
            last_click: None,
            selected: 0,
            keyboard: false,
            query: String::new(),
            profile: vec![],
            preview: None,
            positions: [None; 32],
            wall_key: (apps::Wallpaper::Banner, 0),
            month: 0,
            clip: String::new(),
            notice: String::new(),
            mouse: true,
            history: vec![],
            wall: None,
            cell_pixels: None,
            picture: None,
        }
    }
}
fn areas(r: Rect) -> (Rect, Rect) {
    let (work, bar, _) = layout(r, apps::bar());
    (work, bar)
}
fn layout(r: Rect, position: u8) -> (Rect, Rect, Rect) {
    let (w, h) = (r.width, r.height);
    let side = w.min(13);
    let row = h.min(1);
    let (mut work, bar) = match position {
        1 => (Rect::new(0, row, w, h - row), Rect::new(0, 0, w, row)),
        2 => (Rect::new(side, 0, w - side, h), Rect::new(0, 0, side, h)),
        3 => (
            Rect::new(0, 0, w - side, h),
            Rect::new(w - side, 0, side, h),
        ),
        _ => (Rect::new(0, 0, w, h - row), Rect::new(0, h - row, w, row)),
    };
    let strip = work.height.min(1);
    work.height -= strip;
    let status = Rect::new(
        work.x,
        if position == 1 { work.bottom() } else { 0 },
        work.width,
        strip,
    );
    if position != 1 {
        work.y += strip
    }
    (work, bar, status)
}
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(
            stdout(),
            DisableBracketedPaste,
            DisableMouseCapture,
            LeaveAlternateScreen,
            crossterm::cursor::Show
        );
        let _ = disable_raw_mode();
    }
}
pub use session::run;
fn desktop(resume: bool, failed: bool) -> io::Result<bool> {
    enable_raw_mode()?;
    let _guard = Restore;
    execute!(
        stdout(),
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableBracketedPaste
    )?;
    let mut t = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut d = Desk {
        center: inbox::Center::account(),
        cell_pixels: sixel::probe(),
        ..Desk::default()
    };
    apps::set_graphics(d.cell_pixels.is_some());
    if resume {
        d.open(10, areas(t.get_frame().area()).0);
        if failed {
            d.modal = Some((
                0,
                crate::plugins::popup::Popup::error(tr("upgrade.reload_failed")),
            ));
        }
    }
    let mut meter = Meter::default();
    meter.sample();
    std::thread::sleep(Duration::from_millis(110));
    let mut s = meter.sample();
    d.history.push(s.cpu as u64);
    let mut next = Instant::now() + Duration::from_secs(2);
    let mut dirty = true;
    loop {
        if d.updates.poll() {
            d.center.refresh();
            dirty = true;
        }
        dirty |= d.center.expire();
        let mut needs_poll = false;
        d.wins.retain_mut(|w| {
            needs_poll |= w.view.pending();
            match w.view.poll() {
                Update::Idle => {}
                Update::Close => {
                    dirty = true;
                    return false;
                }
                Update::Redraw => dirty |= !w.mini,
                Update::Wallpaper => {
                    d.wall = None;
                    dirty = true
                }
            }
            true
        });
        if Instant::now() >= next {
            d.center.refresh();
            s = meter.sample();
            d.history.insert(0, s.cpu as u64);
            d.history.truncate(180);
            next = Instant::now() + Duration::from_secs(2);
            dirty = true
        }
        if d.modal.is_none() && d.menu.is_none() {
            if let Some(request) = d.active().and_then(|i| d.wins[i].view.take_request()) {
                use crate::core::program::Request;
                match request {
                    Request::ReloadDesktop => {
                        if d.wins.len() == 1 {
                            return Ok(true);
                        }
                        d.modal = Some((
                            0,
                            crate::plugins::popup::Popup::warning(tr("upgrade.close_others")),
                        ));
                    }
                    Request::Edit(path) => {
                        d.launch(
                            0,
                            || crate::plugins::editor(&path),
                            areas(t.get_frame().area()).0,
                        );
                    }
                    Request::Copy(text) => {
                        d.clip = text;
                        d.notice = tr("common.copied_alt_v").into();
                    }
                }
                dirty = true;
            }
            if let Some(i) = d.active() {
                dirty |= d.present_popup(i);
            }
        }
        if dirty {
            // Ratatui cannot see a SIXEL overlay in its previous text buffer.
            if d.picture.is_some()
                && (d.wall.is_none()
                    || !apps::wallpaper()
                    || d.wall_key != (apps::source(), apps::quality()))
            {
                t.clear()?;
            }
            let frame = t.draw(|f| d.draw(f, &s))?;
            if let (Some(picture), Some(wall)) = (&mut d.picture, &d.wall) {
                picture.present(frame.buffer, wall, &mut stdout().lock())?;
            }
            dirty = false
        }
        let timeout = next.saturating_duration_since(Instant::now());
        if !event::poll(if needs_poll {
            timeout.min(Duration::from_millis(33))
        } else {
            timeout
        })? {
            continue;
        }
        let a = areas(t.get_frame().area()).0;
        let ev = event::read()?;
        if matches!(ev, Event::Resize(..)) {
            d.wall = None;
        }
        dirty = true;
        if let Some((owner, popup)) = &mut d.modal {
            if let Some(accepted) = popup.event(&ev, a) {
                let id = *owner;
                d.modal = None;
                if let Some(i) = d.index(id) {
                    d.wins[i].view.answer(accepted)
                }
            }
            continue;
        }
        if d.wins.iter().any(|w| w.view.exclusive()) {
            continue;
        }
        let ok = match ev {
            Event::Key(k) => d.key(k, a, &s),
            Event::Mouse(e) if d.mouse && a.width >= 40 && a.height >= 13 => d.mouse(e, a, &s),
            Event::Paste(v) => {
                if d.menu.is_none() {
                    if let Some(i) = d.active() {
                        d.wins[i].view.paste(&v)
                    }
                }
                true
            }
            Event::Resize(_, _) => {
                d.drag = None;
                d.preview = None;
                d.positions = [None; 32];
                true
            }
            _ => true,
        };
        if !ok {
            break;
        }
    }
    Ok(false)
}
