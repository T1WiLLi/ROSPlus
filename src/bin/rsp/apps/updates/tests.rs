use super::*;
use ratatui::{backend::TestBackend, Terminal};
use std::sync::mpsc;

fn make() -> (Updates, mpsc::Sender<Event>) {
    let (tx, rx) = mpsc::channel();
    (Updates::with_job(rx), tx)
}
fn render(app: &mut Updates, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f, f.area(), &Status::default()))
        .unwrap();
    t.backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect()
}
#[test]
fn cancel_and_advanced_actions_do_not_accidentally_install() {
    let (mut app, tx) = make();
    tx.send(Event::Finished(Ok(State::Ready("9.2.0".into()))))
        .unwrap();
    app.poll();
    let s = Status::default();
    assert!(render(&mut app, 50, 10).contains("9.2.0"));
    app.key(Enter.into(), &s);
    assert!(app.exclusive());
    assert!(app.take_popup().is_some());
    app.answer(false);
    assert!(!app.pending() && !app.exclusive());
    app.key(Char('a').into(), &s);
    assert!(app.advanced.unwrap().at_menu());
}
#[test]
fn real_progress_and_single_reload_request() {
    let (mut app, tx) = make();
    app.installing = true;
    assert!(!app.exclusive());
    tx.send(Event::Phase("upgrade.downloading")).unwrap();
    tx.send(Event::Bytes(7, 10)).unwrap();
    app.poll();
    assert!(render(&mut app, 40, 10).contains("70%"));
    assert!(!app.close());
    tx.send(Event::Phase("upgrade.verifying")).unwrap();
    app.poll();
    assert!(!render(&mut app, 40, 10).contains("70%"));
    tx.send(Event::Finished(Ok(State::Reload))).unwrap();
    app.poll();
    assert!(matches!(app.take_request(), Some(Request::ReloadDesktop)));
    assert!(app.take_request().is_none());
}
#[test]
fn pending_is_explicit_at_small_sizes() {
    let (mut app, tx) = make();
    tx.send(Event::Finished(Ok(State::Pending))).unwrap();
    app.poll();
    assert!(render(&mut app, 45, 10).contains(tr("upgrade.keep")));
    assert!(!app.pending());
    assert!(app.take_request().is_none());
    for h in 4..11 {
        render(&mut app, 10, h);
    }
}
