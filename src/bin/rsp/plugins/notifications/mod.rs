//! Per-account inbox shared by desktop apps, workers and simultaneous SSH sessions.
use crate::core::preferences::tr;
use serde::{Deserialize, Serialize};
use std::{
    io,
    time::{SystemTime, UNIX_EPOCH},
};
mod store;
pub use store::Store;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: u64,
    pub at: u64,
    pub read: bool,
    pub level: Level,
    pub source: String,
    message: String,
    detail: String,
}
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(120)
        .collect()
}
impl Notification {
    /// Source and message are translation keys. Detail must be public, short text.
    pub fn new(source: &str, level: Level, message: &str) -> Self {
        Self {
            id: 0,
            at: 0,
            read: false,
            level,
            source: clean(source),
            message: clean(message),
            detail: String::new(),
        }
    }
    pub fn detail(mut self, value: &str) -> Self {
        self.detail = clean(value);
        self
    }
    pub fn body(&self) -> String {
        let mut text = tr(&self.message).to_string();
        if !self.detail.is_empty() {
            text.push_str(" · ");
            text.push_str(&self.detail);
        }
        clean(&text)
    }
    pub fn send(self) -> io::Result<()> {
        Store::account()?.change(Change::Push(self)).map(|_| ())
    }
    pub fn post(self) {
        crate::core::workers::submit(move || {
            let _ = self.send();
        });
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Inbox {
    pub items: Vec<Notification>,
    pub last_id: u64,
    pub quiet: bool,
    last_release: Option<String>,
}
pub enum Change {
    Push(Notification),
    Read(u64, bool),
    ReadThrough(u64),
    Remove(u64),
    ClearThrough(u64),
    Quiet(bool),
}
impl Inbox {
    pub fn unread(&self) -> usize {
        self.items.iter().filter(|v| !v.read).count()
    }
    fn apply(&mut self, change: Change) -> bool {
        match change {
            Change::Push(mut n) => {
                if n.source == "app.updates" && n.message == "release.available" {
                    if self.last_release.as_ref() == Some(&n.detail) {
                        return false;
                    }
                    self.last_release = Some(n.detail.clone());
                }
                self.last_id = self.last_id.saturating_add(1);
                n.id = self.last_id;
                n.at = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                n.read = false;
                self.items.insert(0, n);
                self.items.truncate(100);
            }
            Change::Read(id, value) => {
                if let Some(n) = self.items.iter_mut().find(|n| n.id == id) {
                    n.read = value
                }
            }
            Change::ReadThrough(id) => {
                for n in &mut self.items {
                    if n.id <= id {
                        n.read = true
                    }
                }
            }
            Change::Remove(id) => self.items.retain(|n| n.id != id),
            Change::ClearThrough(id) => self.items.retain(|n| n.id > id),
            Change::Quiet(value) => self.quiet = value,
        }
        true
    }
}
