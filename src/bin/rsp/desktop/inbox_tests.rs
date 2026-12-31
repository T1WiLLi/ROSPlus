use super::*;
use crate::plugins::notifications::{Change, Level, Notification, Store};
use inbox::Action;
use ratatui::backend::TestBackend;
struct Fixture(std::path::PathBuf);
impl Fixture {
    fn new(label: &str) -> Self {
        let p = std::env::temp_dir().join(format!("rsp-notify-{label}-{}", std::process::id()));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn store(&self) -> Store {
        Store::at(self.0.join("history.json"))
    }
    fn desk(&self) -> Desk {
        let mut d = Desk::default();
        d.center.store = Some(self.store());
        d.center.refresh();
        d
    }
    fn send(&self, s: &str) {
        self.store()
            .change(Change::Push(
                Notification::new("app.updates", Level::Info, "release.available").detail(s),
            ))
            .unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap()
    }
}
fn draw(d: &mut Desk, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| d.draw(f, &Status::default())).unwrap();
    t.backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect()
}
fn click(d: &mut Desk, a: Rect, action: Action) {
    let r = d
        .buttons
        .iter()
        .find(|(_, c)| *c == Cmd::Notify(action))
        .unwrap()
        .0;
    d.mouse(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x + 1,
            row: r.y,
            modifiers: KeyModifiers::NONE,
        },
        a,
        &Status::default(),
    );
}
#[test]
fn banner_click_opens_updates_once_and_syncs_other_login() {
    let f = Fixture::new("click");
    let mut d = f.desk();
    let mut other = f.desk();
    let a = areas(Rect::new(0, 0, 80, 24)).0;
    d.open(5, a);
    f.send("v4.5.6");
    d.center.refresh();
    other.center.refresh();
    assert!(draw(&mut d, 80, 24).contains("v4.5.6"));
    click(&mut d, a, Action::Open(1));
    assert_eq!(d.wins.last().unwrap().kind, 10);
    other.center.refresh();
    assert_eq!(other.center.log.unread(), 0);
    assert!(other.center.toast.is_none());
    assert_eq!(f.desk().center.log.items.len(), 1);
}
#[test]
fn compact_inbox_navigation_and_clear_confirmation() {
    let f = Fixture::new("small");
    let s = Status::default();
    let mut d = f.desk();
    let a = areas(Rect::new(0, 0, 54, 15)).0;
    for i in 0..12 {
        f.send(&format!("v9.0.{i}"));
    }
    d.center.refresh();
    d.updates.available = Some("v9.0.11".into());
    draw(&mut d, 54, 15);
    click(&mut d, a, Action::Hide);
    assert!(draw(&mut d, 54, 15).contains("✉ 12"));
    click(&mut d, a, Action::Toggle);
    assert!(draw(&mut d, 54, 15).contains("v9.0.11"));
    click(&mut d, a, Action::Page(true));
    assert!(draw(&mut d, 54, 15).contains("v9.0.10"));
    click(&mut d, a, Action::Page(false));
    assert!(draw(&mut d, 54, 15).contains("v9.0.11"));
    assert_eq!(d.center.log.unread(), 12);
    d.key(End.into(), a, &s);
    assert!(draw(&mut d, 54, 15).contains("v9.0.0"));
    d.key(Char('r').into(), a, &s);
    assert_eq!(d.center.log.unread(), 11);
    d.key(Delete.into(), a, &s);
    d.key(Char('a').into(), a, &s);
    assert_eq!(d.center.log.unread(), 0);
    d.key(Char('c').into(), a, &s);
    d.key(Esc.into(), a, &s);
    assert_eq!(f.store().load().unwrap().items.len(), 11);
    d.key(F(11).into(), a, &s);
    d.key(Char('c').into(), a, &s);
    f.send("v9.0.12");
    d.key(Enter.into(), a, &s);
    assert_eq!(d.center.log.items.len(), 1);
    assert_eq!(d.center.log.unread(), 1);
}
#[test]
fn quiet_mode_persists_and_keeps_unread_badge() {
    let f = Fixture::new("quiet");
    let mut d = f.desk();
    let a = areas(Rect::new(0, 0, 80, 24)).0;
    d.command(Cmd::Notify(Action::Toggle), a);
    d.command(Cmd::Notify(Action::Quiet), a);
    let mut d = f.desk();
    f.send("v4.5.6");
    d.center.refresh();
    assert!(d.center.toast.is_none());
    assert!(draw(&mut d, 80, 24).contains("✉ 1"));
    for side in 0..4 {
        let bar = layout(Rect::new(0, 0, 54, 15), side).1;
        let mut t = Terminal::new(TestBackend::new(54, 15)).unwrap();
        d.buttons.clear();
        t.draw(|frame| d.taskbar(frame, bar, &Status::default()))
            .unwrap();
        let bell = d
            .buttons
            .iter()
            .find(|(_, c)| *c == Cmd::Notify(Action::Toggle))
            .unwrap()
            .0;
        assert!(bar.contains(Position::new(bell.x, bell.y)));
        assert!(d
            .buttons
            .iter()
            .all(|(r, c)| *c == Cmd::Notify(Action::Toggle) || !r.intersects(bell)));
    }
}
