//! A live panel never owns focus or blocks closing the window.
use super::*;
#[derive(Default)]
pub(super) struct Feed {
    pub verb: Option<&'static str>,
    next: Option<std::time::Instant>,
    rx: Option<Receiver<ResultPage>>,
}
impl<M: Model> Manager<M> {
    pub(super) fn refresh_panel(&mut self) -> bool {
        let Some(verb) = self.feed.verb else {
            return false;
        };
        let (Some(report), Some(id)) = (&mut self.report, &self.target) else {
            self.feed = Feed::default();
            return false;
        };
        if let Some(rx) = &self.feed.rx {
            let lines = match rx.try_recv() {
                Ok(Ok(Page::Report(lines))) => lines,
                Err(mpsc::TryRecvError::Empty) => return false,
                _ => {
                    self.feed = Feed::default();
                    self.popup = Some(Popup::error(tr("mgr.error")));
                    return true;
                }
            };
            self.feed.rx = None;
            report.replace(lines);
            return true;
        }
        let now = std::time::Instant::now();
        if self.feed.next.is_none() {
            self.feed.next = Some(now + std::time::Duration::from_secs(5))
        }
        if self.feed.next.is_some_and(|at| now >= at) {
            self.feed.next = None;
            let id = id.clone();
            let (tx, rx) = mpsc::channel();
            if crate::core::workers::submit(move || {
                let _ = tx.send(M::run(&id, verb, ""));
            }) {
                self.feed.rx = Some(rx)
            }
        }
        false
    }
}
