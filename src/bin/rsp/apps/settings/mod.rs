use crate::core::background::MAX_QUALITY;
use crate::core::{list::ListState, metrics::Status, preferences::*, program::*};
use crate::plugins::popup::Popup;
use crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::prelude::*;
use ratatui::widgets::Paragraph;
#[derive(Default)]
pub struct Settings {
    popup: Option<Popup>,
    list: ListState,
    query: String,
    editing: bool,
    job: Option<std::sync::mpsc::Receiver<Result<(), &'static str>>>,
}
impl Settings {
    fn change(&mut self, next: bool) {
        let mut p = preferences();
        match self.list.idx {
            0 => p.theme = (p.theme + if next { 1 } else { THEMES.len() - 1 }) % THEMES.len(),
            1 => cycle_language(&mut p, next),
            3 => p.bar = (p.bar + if next { 1 } else { 3 }) % 4,
            4 => p.hide_wallpaper = !p.hide_wallpaper,
            5 => p.colored_border = !p.colored_border,
            6 => p.hide_widgets = !p.hide_widgets,
            7 => p.ram_percent = !p.ram_percent,
            8 => p.disk_percent = !p.disk_percent,
            9 => p.disk_used = !p.disk_used,
            10 => p.no_snap = !p.no_snap,
            11 => p.compact = !p.compact,
            12 => p.hide_hints = !p.hide_hints,
            13 => {
                if self.job.is_none() {
                    self.editing = true;
                    self.query.clear();
                    self.list.notice.clear()
                }
                return;
            }
            14 => {
                p.quality = if next {
                    (quality() + 1).min(MAX_QUALITY)
                } else {
                    (quality() - 1).max(1)
                }
            }
            15 => p.cycle_source(next, crate::core::background::cached()),
            16 => p.positions = [None; 32],
            17 => p.files.start_pinned = !p.files.start_pinned,
            18 => p.files.hidden = !p.files.hidden,
            19 => p.files.sort_size = !p.files.sort_size,
            20 => p.files.hide_sidebar = !p.files.hide_sidebar,
            2 => {
                p.offset = match (p.offset, next) {
                    (None, true) => Some(0),
                    (None, false) => Some(-1),
                    (Some(14), true) => Some(-12),
                    (Some(-12), false) => Some(14),
                    (Some(-1), true) | (Some(0), false) => None,
                    (Some(n), _) => Some(if next { n + 1 } else { n - 1 }),
                }
            }
            _ => return,
        }
        let saved = save(p);
        self.list.notice = if saved.is_ok() {
            tr("common.saved")
        } else {
            {
                self.popup = Some(Popup::warning(tr("common.session_only")));
                ""
            }
        }
        .into();
    }
    pub fn poll_image(&mut self) -> bool {
        let Some(rx) = &self.job else { return false };
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            _ => Err("Image"),
        };
        self.job = None;
        self.list.notice = match result {
            Ok(()) => {
                let mut p = preferences();
                p.custom = true;
                p.banner = false;
                p.hide_wallpaper = false;
                if save(p).is_ok() {
                    use crate::plugins::notifications::{Level, Notification};
                    let _ = Notification::new("app.settings", Level::Success, "common.image_saved")
                        .send();
                    tr("common.image_saved")
                } else {
                    {
                        self.popup = Some(Popup::warning(tr("common.session_only")));
                        ""
                    }
                }
            }
            Err(msg) => {
                let reason = match msg {
                    "Max 8 MiB" => "error.image_size",
                    "Cache" | "HOME" => "error.image_cache",
                    "HTTPS" | "URL / HTTPS" => "error.https",
                    _ => "error.image",
                };
                self.popup = Some(Popup::error(tr(reason)));
                ""
            }
        }
        .into();
        true
    }

    fn input(&mut self, k: KeyCode) {
        use KeyCode::*;
        if self.editing {
            match k {
                Enter => {
                    let url = std::mem::take(&mut self.query);
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.job = Some(rx);
                    self.editing = false;
                    self.list.notice = tr("common.downloading").into();
                    std::thread::spawn(move || {
                        let _ = tx.send(crate::core::background::download(url));
                    });
                }
                Esc => {
                    self.query.clear();
                    self.editing = false
                }
                Backspace => {
                    self.query.pop();
                }
                Char(c) if !c.is_control() && self.query.len() < 2048 => self.query.push(c),
                _ => {}
            }
            return;
        }

        match k {
            Left | Right | Enter => self.change(k != Left),
            _ => {
                if self.job.is_none() {
                    self.list.notice.clear();
                }
                self.list.navigate(k)
            }
        }
    }
}
impl Program for Settings {
    fn label(&self) -> &'static str {
        tr("common.settings")
    }
}
impl UiApplication for Settings {
    fn take_popup(&mut self) -> Option<Popup> {
        self.popup.take()
    }
    fn dimensions(&self) -> (u16, u16) {
        (51, 26)
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        self.input(k.code)
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        use KeyCode::*;
        if self.editing {
            return;
        }
        let select = if e.column == r.x + 13 { Left } else { Enter };
        if let Some(k) = self.list.click(e, r, Null, select) {
            self.input(k)
        }
    }
    fn editing(&self) -> bool {
        self.editing
    }
    fn paste(&mut self, v: &str) {
        if self.editing {
            for c in v.chars().take(2048) {
                if !c.is_control() {
                    self.input(KeyCode::Char(c))
                }
            }
        }
    }

    fn draw(&mut self, f: &mut Frame, r: Rect, _: &Status) {
        let mut lines: Vec<Line> = vec![];
        let title: String;
        let subtitle: String;
        if r.width < 10 || r.height < 4 {
            return;
        }
        let accent = accent();
        if self.editing {
            let head = Rect::new(r.x, r.y, r.width, 1);
            let body = Rect::new(r.x, r.y + 2, r.width, r.height - 3);
            let foot = Rect::new(r.x, r.bottom() - 1, r.width, 1);
            f.render_widget(
                Paragraph::new(" URL HTTPS · PNG / JPEG / WebP · 8 MiB")
                    .bg(BAR)
                    .fg(accent),
                head,
            );
            let tail: String = self
                .query
                .chars()
                .rev()
                .take((r.width - 3) as usize)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            f.render_widget(Paragraph::new(format!(" {tail}▏")).fg(TEXT), body);
            f.render_widget(
                Paragraph::new(tr("common.enter_apply_esc_cancel")).bg(BAR),
                foot,
            );
            return;
        }

        title = tr("common.preferences").into();
        subtitle = tr("common.change").into();
        let p = preferences();
        for (name, value) in [
            (
                "Accent",
                [
                    tr("common.lavender"),
                    tr("common.mint"),
                    tr("common.pink"),
                    "Cyan",
                ][p.theme]
                    .to_owned(),
            ),
            (tr("common.language"), tr("language.name").into()),
            (
                tr("common.time_zone"),
                p.offset
                    .map(|v| format!("UTC{v:+}"))
                    .unwrap_or_else(|| tr("common.system").into()),
            ),
            (
                tr("common.taskbar"),
                [
                    tr("common.bottom"),
                    tr("common.top"),
                    tr("common.left"),
                    tr("common.right"),
                ][p.bar as usize]
                    .into(),
            ),
            (tr("common.wallpaper"), toggle(wallpaper())),
            (
                tr("common.border"),
                if colored_border() {
                    tr("common.theme")
                } else {
                    tr("common.white")
                }
                .into(),
            ),
            ("Widgets", toggle(widgets())),
            ("RAM", if p.ram_percent { "%" } else { "Mo" }.into()),
            (
                tr("common.storage"),
                if p.disk_percent { "%" } else { "Go" }.into(),
            ),
            (
                tr("common.disk"),
                if p.disk_used {
                    tr("common.used")
                } else {
                    tr("common.free")
                }
                .into(),
            ),
            (tr("common.snap_alt"), toggle(snap())),
            (
                tr("common.icons"),
                if compact() {
                    tr("common.compact")
                } else {
                    tr("common.large")
                }
                .into(),
            ),
            (tr("common.hints"), toggle(hints())),
            ("URL image", tr("common.paste_https_link").into()),
            (
                tr("common.quality"),
                format!(
                    "{} / {MAX_QUALITY}  ·  {}",
                    quality(),
                    match quality() {
                        8..=10 if !graphics() => tr("common.quality_fallback"),
                        8 => "854×480 · SIXEL",
                        9 => "1024×576 · SIXEL",
                        10 => "1280×720 · SIXEL",
                        _ => tr("common.quality_range"),
                    }
                ),
            ),
            (
                tr("common.source"),
                match source() {
                    Wallpaper::Custom => tr("wallpaper.custom"),
                    Wallpaper::Banner => tr("wallpaper.default"),
                    Wallpaper::Mountains => tr("common.mountains"),
                }
                .into(),
            ),
            (tr("common.layout"), tr("common.reset").into()),
            (
                tr("app.files"),
                if p.files.start_pinned {
                    tr("files.pinned")
                } else {
                    tr("files.home")
                }
                .into(),
            ),
            (tr("files.dotfiles"), toggle(p.files.hidden)),
            (
                tr("files.sort"),
                if p.files.sort_size {
                    tr("files.size")
                } else {
                    tr("files.name")
                }
                .into(),
            ),
            (tr("files.sidebar"), toggle(!p.files.hide_sidebar)),
        ] {
            lines.push(Line::from(vec![
                format!(" {name:<12}").into(),
                format!("‹ {value} ›").fg(accent),
            ]))
        }

        self.list.draw(f, r, title, subtitle, lines);
    }
    fn poll(&mut self) -> Update {
        if self.poll_image() {
            Update::Wallpaper
        } else {
            Update::Idle
        }
    }
    fn pending(&self) -> bool {
        self.job.is_some()
    }
}

pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Settings::default()))
}
