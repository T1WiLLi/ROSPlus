use super::*;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{backend::TestBackend, Terminal};
fn event(x: u16, y: u16, kind: MouseEventKind) -> MouseEvent {
    MouseEvent {
        column: x,
        row: y,
        kind,
        modifiers: KeyModifiers::NONE,
    }
}
#[test]
fn popup_clamps_navigates_and_dismisses() {
    let mut m = ContextMenu::new(Rect::new(60, 40, 4, 1), 3, 0);
    let mut t = Terminal::new(TestBackend::new(23, 6)).unwrap();
    m.key(KeyCode::Up);
    t.draw(|f| m.draw(f, f.area(), &["A", "B", "C"])).unwrap();
    assert!(matches!(m.key(KeyCode::Enter), Choice::Pick(2)));
    assert!(matches!(
        m.mouse(event(0, 0, MouseEventKind::Down(MouseButton::Left))),
        Choice::Dismiss
    ));
    assert!(matches!(
        m.mouse(event(8, 2, MouseEventKind::Down(MouseButton::Left))),
        Choice::Pick(0)
    ));
}
#[test]
fn drag_keeps_both_panes_visible_and_does_not_activate_buttons() {
    let mut split = SplitPane::default();
    let mut t = Terminal::new(TestBackend::new(82, 20)).unwrap();
    let r = Rect::new(1, 1, 80, 18);
    t.draw(|f| {
        split.draw(f, r);
    })
    .unwrap();
    assert!(split.mouse(event(27, 4, MouseEventKind::Down(MouseButton::Left)), r));
    assert!(split.mouse(event(80, 4, MouseEventKind::Drag(MouseButton::Left)), r));
    assert_eq!(split.width(r), 43);
    split.reset();
    assert!(!split.mouse(event(30, 4, MouseEventKind::Drag(MouseButton::Left)), r));
}
