use super::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};
#[derive(Default)]
pub(super) struct Updates {
    pub(super) available: Option<String>,
    next: Option<Instant>,
    until: Option<Instant>,
    request: Option<Receiver<Result<Option<String>, String>>>,
}
impl Updates {
    pub(super) fn poll(&mut self) -> bool {
        let now = Instant::now();
        if self.request.is_none() && self.next.is_none_or(|deadline| now >= deadline) {
            self.next = Some(now + Duration::from_secs(3600));
            let (tx, rx) = mpsc::channel();
            self.request = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(
                    crate::releases::latest().map(|r| r.filter(|v| v.newer()).map(|v| v.tag_name)),
                );
            });
        }
        if let Some(rx) = &self.request {
            match rx.try_recv() {
                Ok(Ok(tag)) => {
                    self.request = None;
                    if tag != self.available {
                        self.until = tag.as_ref().map(|_| now + Duration::from_secs(10));
                        self.available = tag;
                        return true;
                    }
                }
                Err(TryRecvError::Empty) => {}
                _ => self.request = None,
            }
        }
        if self.until.is_some_and(|t| now >= t) {
            self.until = None;
            return true;
        }
        false
    }
}
impl Desk {
    pub(super) fn update_toast(&mut self, f: &mut Frame, a: Rect) {
        if self.menu.is_some() || self.modal.is_some() || self.updates.until.is_none() {
            return;
        }
        if self.wins.iter().any(|w| w.kind == 10 && !w.mini) {
            self.updates.until = None;
            return;
        }
        let Some(tag) = self.updates.available.as_ref() else {
            return;
        };
        let width = 40.min(a.width);
        if a.height < 6 {
            return;
        }
        let r = Rect::new(a.right() - width, a.bottom() - 6, width, 5);
        let title = format!(" ROSPlus {tag} ");
        crate::core::panel::panel(f, r, FACE, GREEN, &title);
        center(
            f,
            Rect::new(r.x + 1, r.y + 1, r.width - 2, 1),
            tr("release.available"),
            TEXT,
        );
        center(
            f,
            Rect::new(r.x + 1, r.y + 3, r.width - 2, 1),
            tr("release.open"),
            apps::accent(),
        );
        self.buttons.push((r, Cmd::Open(10)));
    }
}
