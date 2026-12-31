use super::inbox::Action;
use super::*;
use crate::plugins::notifications::{Level, Notification};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct Updates {
    pub(super) available: Option<String>,
    next: Option<Instant>,
    request: Option<Receiver<Result<Option<String>, String>>>,
}
impl Updates {
    pub(super) fn poll(&mut self) -> bool {
        let now = Instant::now();
        if self.request.is_none() && self.next.is_none_or(|t| now >= t) {
            self.next = Some(now + Duration::from_secs(3600));
            let (tx, rx) = mpsc::channel();
            self.request = Some(rx);
            std::thread::spawn(move || {
                let tag =
                    crate::releases::latest().map(|r| r.filter(|v| v.newer()).map(|v| v.tag_name));
                if let Ok(Some(value)) = &tag {
                    let _ = Notification::new("app.updates", Level::Info, "release.available")
                        .detail(value)
                        .send();
                }
                let _ = tx.send(tag);
            });
        }
        if let Some(rx) = &self.request {
            match rx.try_recv() {
                Ok(Ok(tag)) => {
                    self.request = None;
                    self.available = tag;
                    return true;
                }
                Err(TryRecvError::Empty) => {}
                _ => self.request = None,
            }
        }
        false
    }
}

fn badge(n: &Notification) -> (&'static str, Color) {
    match n.level {
        Level::Info => ("◆", TEAL),
        Level::Success => ("✓", GREEN),
        Level::Warning => ("▲", Color::Rgb(250, 205, 135)),
        Level::Error => ("!", PINK),
    }
}
impl Desk {
    pub(super) fn update_toast(&mut self, f: &mut Frame, a: Rect) {
        if self.menu.is_some() || self.modal.is_some() || a.height < 6 {
            return;
        }
        let Some((id, _)) = self.center.toast else {
            return;
        };
        let Some(n) = self.center.log.items.iter().find(|n| n.id == id) else {
            return;
        };
        let (symbol, color) = badge(n);
        let w = 46.min(a.width);
        let r = Rect::new(a.right() - w, a.bottom() - 6, w, 6);
        let title = format!("{symbol}  {}", tr(&n.source));
        crate::core::panel::panel(f, r, FACE, color, &title);
        f.render_widget(
            Paragraph::new(n.body())
                .wrap(Wrap { trim: true })
                .fg(TEXT)
                .bold(),
            Rect::new(r.x + 2, r.y + 1, w - 4, 3),
        );
        center(
            f,
            Rect::new(r.x + 1, r.y + 4, w - 2, 1),
            tr("notifications.open"),
            apps::accent(),
        );
        self.buttons.push((r, Cmd::Notify(Action::Open(id))));
        self.button(
            f,
            Rect::new(r.right() - 5, r.y, 3, 1),
            "×",
            TEXT,
            Cmd::Notify(Action::Hide),
        );
    }

    pub(super) fn draw_inbox(&mut self, f: &mut Frame, a: Rect) {
        let w = a.width.min(54);
        let rows = ((a.height - 6) / 5).clamp(1, 8);
        let h = rows * 5 + 6;
        let r = Rect::new(
            a.right() - w,
            if apps::bar() == 1 {
                a.y
            } else {
                a.bottom() - h
            },
            w,
            h,
        );
        let x = r.x + 1;
        let y = r.y + 1;
        let width = w - 2;
        let unread = self.center.log.unread();
        let title = format!(
            "{}  ·  {unread} {}",
            tr("notifications.title"),
            tr("notifications.unread")
        );
        crate::core::panel::panel(f, r, FACE, Color::White, &title);
        self.buttons.push((r, Cmd::Notify(Action::Stay)));
        self.button(
            f,
            Rect::new(r.right() - 5, r.y, 3, 1),
            "×",
            TEXT,
            Cmd::Notify(Action::Close),
        );
        let half = width / 2;
        let quiet = self.center.log.quiet;
        self.button(
            f,
            Rect::new(x, y, half, 1),
            tr("notifications.all"),
            apps::accent(),
            Cmd::Notify(Action::All),
        );
        self.button(
            f,
            Rect::new(x + half, y, width - half, 1),
            tr(if quiet {
                "notifications.quiet"
            } else {
                "notifications.sound"
            }),
            if quiet { PINK } else { TEAL },
            Cmd::Notify(Action::Quiet),
        );
        let count = self.center.log.items.len();
        let page = rows as usize;
        let index = self.center.cursor;
        self.center.rows = page;
        self.center.first = self
            .center
            .first
            .min(index)
            .min(count.saturating_sub(page))
            .max((index + 1).saturating_sub(page));
        if count == 0 {
            center(
                f,
                Rect::new(x, y + 3, width, 1),
                tr("notifications.empty"),
                DIM,
            );
        }
        for i in self.center.first..count.min(self.center.first + page) {
            let n = &self.center.log.items[i];
            let id = n.id;
            let (mark, color) = badge(n);
            let top = y + 2 + 5 * (i - self.center.first) as u16;
            let card = Rect::new(x, top, width, 4);
            let active = i == index || self.hot(card);
            fill(f, card, if active { HI } else { INK });
            let label = format!(
                "{} {mark} {}",
                if n.read { "○" } else { "●" },
                tr(&n.source)
            );
            f.render_widget(
                Paragraph::new(label)
                    .fg(if n.read { DIM } else { color })
                    .bold(),
                Rect::new(x + 1, top, width - 21, 1),
            );
            text(f, x + width - 20, top, &apps::stamp(n.at), fg(DIM));
            f.render_widget(
                Paragraph::new(n.body())
                    .wrap(Wrap { trim: true })
                    .fg(if n.read { DIM } else { TEXT }),
                Rect::new(x + 2, top + 1, width - 3, 3),
            );
            self.buttons.push((card, Cmd::Notify(Action::Open(id))));
            self.button(
                f,
                Rect::new(x + width - 8, top, 4, 1),
                if n.read { "●" } else { "✓" },
                TEAL,
                Cmd::Notify(Action::Read(id)),
            );
            self.button(
                f,
                Rect::new(x + width - 4, top, 4, 1),
                "×",
                PINK,
                Cmd::Notify(Action::Remove(id)),
            );
        }
        let bottom = r.bottom() - 2;
        let hint = if self.center.unavailable {
            "notifications.failure"
        } else {
            "notifications.hint"
        };
        center(
            f,
            Rect::new(x, bottom - 1, width, 1),
            tr(hint),
            if self.center.unavailable { PINK } else { DIM },
        );
        if count > 0 {
            let page_label = format!(
                "{}–{} / {count}",
                self.center.first + 1,
                (self.center.first + page).min(count)
            );
            center(f, Rect::new(x + 3, bottom, half - 6, 1), &page_label, DIM);
            for (next, arrow, col) in [(false, "↑", x), (true, "↓", x + half - 3)] {
                self.button(
                    f,
                    Rect::new(col, bottom, 3, 1),
                    arrow,
                    TEAL,
                    Cmd::Notify(Action::Page(next)),
                );
            }
            self.button(
                f,
                Rect::new(x + half, bottom, width - half, 1),
                tr(if self.center.clearing.is_some() {
                    "notifications.confirm"
                } else {
                    "notifications.clear"
                }),
                PINK,
                Cmd::Notify(Action::Clear),
            );
        }
    }
}
