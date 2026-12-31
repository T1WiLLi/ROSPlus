use super::*;
use std::{fs, os::unix::fs::PermissionsExt};
fn push() -> Change {
    Change::Push(Notification::new(
        "app.settings",
        Level::Success,
        "common.image_saved",
    ))
}
#[test]
fn bounded_history_and_stale_actions() {
    let mut log = Inbox::default();
    for _ in 0..105 {
        log.apply(push());
    }
    assert_eq!(log.unread(), 100);
    log.apply(Change::ReadThrough(104));
    assert_eq!(log.unread(), 1);
    log.apply(Change::ClearThrough(104));
    assert_eq!(log.items.len(), 1);
    log.apply(Change::Read(105, true));
    assert_eq!(log.unread(), 0);
    log.apply(Change::Read(105, false));
    assert_eq!(log.unread(), 1);
    log.apply(Change::Remove(105));
    assert!(log.items.is_empty());
}
#[test]
fn release_dedup_survives_deletion() {
    let release = |s: &str| {
        Change::Push(Notification::new("app.updates", Level::Info, "release.available").detail(s))
    };
    let mut log = Inbox::default();
    log.apply(release("v1.0.0"));
    log.apply(Change::Remove(1));
    assert!(!log.apply(release("v1.0.0")));
    assert!(log.apply(release("v1.1.0")));
    assert_eq!(log.unread(), 1);
}
#[test]
fn concurrent_writers_private_file_and_restart() {
    let dir = std::env::temp_dir().join(format!("rsp-inbox-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("items.json");
    let store = Store(path.clone());
    store.change(Change::Quiet(true)).unwrap();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..5 {
                    store.change(push()).unwrap();
                }
            });
        }
    });
    let log = Store(path.clone()).load().unwrap();
    assert_eq!(log.unread(), 20);
    assert!(log.quiet);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::write(&path, b"invalid").unwrap();
    assert!(store.change(push()).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"invalid");
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn strips_terminal_control_sequences() {
    let n = Notification::new("app.files", Level::Info, "app.files").detail("\x1b[0m\n\u{202e}ok");
    assert!(!n.body().contains(['\x1b', '\n', '\u{202e}']));
}
