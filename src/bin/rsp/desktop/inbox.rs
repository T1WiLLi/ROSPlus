use super::*;
use crate::plugins::notifications::{Change, Inbox, Store};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    Toggle,
    Close,
    Open(u64),
    Read(u64),
    Remove(u64),
    All,
    Clear,
    Quiet,
    Hide,
    Stay,
    Page(bool),
}
#[derive(Default)]
pub(super) struct Center {
    pub(super) log: Inbox,
    pub(super) cursor: usize,
    pub(super) first: usize,
    pub(super) rows: usize,
    pub(super) toast: Option<(u64, Instant)>,
    pub(super) clearing: Option<u64>,
    pub(super) unavailable: bool,
    pub(super) store: Option<Store>,
    revision: Option<(u64, i64, i64)>,
}
impl Center {
    pub(super) fn account() -> Self {
        let mut panel = Self {
            store: Store::account().ok(),
            ..Self::default()
        };
        panel.refresh();
        panel.toast = None;
        panel
    }
    pub(super) fn refresh(&mut self) -> bool {
        if let Some(store) = &self.store {
            let revision = store.revision().ok();
            if revision.is_some() && self.revision == revision && !self.unavailable {
                return self.expire();
            }
            match store.load() {
                Ok(log) => {
                    self.revision = revision;
                    self.replace(log);
                }
                Err(_) => self.unavailable = true,
            }
        }
        self.expire()
    }
    pub(super) fn expire(&mut self) -> bool {
        if self.toast.is_some_and(|(_, t)| Instant::now() >= t) {
            self.toast = None;
            return true;
        }
        false
    }
    pub(super) fn replace(&mut self, log: Inbox) {
        self.unavailable = false;
        if log.last_id > self.log.last_id {
            if let Some(new) = log.items.first().filter(|n| !n.read && !log.quiet) {
                self.toast = Some((new.id, Instant::now() + Duration::from_secs(10)));
            }
            if let Some(old) = self.log.items.get(self.cursor) {
                self.cursor = log.items.iter().position(|n| n.id == old.id).unwrap_or(0);
            }
        }
        if log.quiet
            || self
                .toast
                .is_some_and(|(id, _)| !log.items.iter().any(|n| n.id == id && !n.read))
        {
            self.toast = None;
        }
        self.cursor = self.cursor.min(log.items.len().saturating_sub(1));
        self.log = log;
    }
    fn change(&mut self, change: Change) {
        self.revision = None;
        if let Some(store) = &self.store {
            match store.change(change) {
                Ok(log) => self.replace(log),
                Err(_) => self.unavailable = true,
            }
        } else {
            self.unavailable = true;
        }
    }
}
impl Desk {
    pub(super) fn notification_key(&mut self, key: KeyCode, a: Rect) -> bool {
        use Action::*;
        let panel = &mut self.center;
        let current = panel.log.items.get(panel.cursor).map(|v| v.id);
        let last = panel.log.items.len().saturating_sub(1);
        let page = panel.rows.max(1);
        let act = match key {
            Esc | F(11) | Char('q') => Close,
            Char('a') => All,
            Char('d') => Quiet,
            Char('c') if panel.clearing.is_none() => Clear,
            Enter if panel.clearing.is_some() => Clear,
            Enter => current.map(Open).unwrap_or(Stay),
            Char('r') => current.map(Read).unwrap_or(Stay),
            Delete => current.map(Remove).unwrap_or(Stay),
            _ => {
                panel.cursor = match key {
                    Home => 0,
                    End => last,
                    Up | BackTab => panel.cursor.saturating_sub(1),
                    Down | Tab => (panel.cursor + 1).min(last),
                    PageUp => panel.cursor.saturating_sub(page),
                    PageDown => (panel.cursor + page).min(last),
                    _ => panel.cursor,
                };
                Stay
            }
        };
        self.command(Cmd::Notify(act), a)
    }
    pub(super) fn notification_action(&mut self, act: Action, a: Rect) {
        use Action::*;
        let panel = &mut self.center;
        let confirm = panel.clearing.take();
        match act {
            Close => return,
            Toggle => {
                panel.refresh();
                panel.toast = None;
                panel.cursor = 0;
                panel.first = 0;
            }
            Hide => {
                panel.toast = None;
                return;
            }
            Stay => {}
            Page(next) => {
                let step = panel.rows.max(1);
                panel.cursor = if next {
                    (panel.cursor + step).min(panel.log.items.len().saturating_sub(1))
                } else {
                    panel.cursor.saturating_sub(step)
                };
            }
            Read(id) => {
                if let Some(item) = panel.log.items.iter().find(|v| v.id == id) {
                    panel.change(Change::Read(id, !item.read))
                }
            }
            All => panel.change(Change::ReadThrough(panel.log.last_id)),
            Quiet => panel.change(Change::Quiet(!panel.log.quiet)),
            Remove(id) => panel.change(Change::Remove(id)),
            Clear => {
                if let Some(last) = confirm {
                    panel.change(Change::ClearThrough(last))
                } else if !panel.log.items.is_empty() {
                    panel.clearing = Some(panel.log.last_id)
                }
            }
            Open(id) => {
                let Some(item) = panel.log.items.iter().find(|v| v.id == id) else {
                    return;
                };
                let target = APPS.iter().position(|app| app.title == item.source);
                panel.change(Change::Read(id, true));
                if let Some(kind) = target {
                    self.open(kind, a);
                    return;
                }
            }
        }
        self.menu = Some(Menu::Notifications)
    }
}
