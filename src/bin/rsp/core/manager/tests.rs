use super::*;
struct Sample;
impl Model for Sample {
    const TITLE: &'static str = "app.accounts";
    const HEADER: &'static str = "acct.header";
    fn actions(_: &str) -> Vec<Action> {
        vec![Action("revoke", "acct.revoke")]
    }
    fn run(_: &str, verb: &str, _: &str) -> ResultPage {
        assert_eq!(verb, "list");
        Ok(Page::Rows(vec![Item(
            "example".into(),
            "example".into(),
            TEXT,
        )]))
    }
}
#[test]
fn modal_can_cancel_without_running() {
    let mut m = launch::<Sample>().ok().unwrap();
    for _ in 0..1000 {
        m.poll();
        if !m.pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let status = Status::default();
    for k in [Enter, Enter] {
        m.key(KeyEvent::from(k), &status);
    }
    assert!(m.take_popup().is_some());
    m.answer(false);
    assert!(!m.pending());
    assert!(!m.editing());
}
