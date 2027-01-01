use super::*;
use ratatui::{backend::TestBackend, Terminal};
fn screen(m: &mut Manager<Sample>, width: u16, height: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(width, height)).unwrap();
    t.draw(|f| m.draw(f, f.area(), &Status::default())).unwrap();
    t.backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect()
}
#[test]
fn running_job_keeps_navigation_and_displays_context() {
    let mut m = Manager::<Sample>::new();
    m.install(vec![
        Card::new("a", "◆", "Alpha", "ON", "", MINT),
        Card::new("b", "◇", "Beta", "OFF", "", MUTED),
    ]);
    let (_tx, rx) = mpsc::channel();
    m.work = Some(rx);
    assert!(m.busy() && !m.close());
    assert!(matches!(m.poll(), Update::Redraw));
    let text = screen(&mut m, 80, 14);
    assert!(text.contains(tr("jobs.loading")) && text.contains("━"));
    m.input(Down);
    m.input(Enter);
    assert_eq!(m.list.idx, 1);
    assert!(m.target.is_none());
}
#[test]
fn preview_button_confirms_and_hidden_actions_never_run() {
    let mut m = Manager::<Sample>::new();
    m.install(vec![Card::new("a", "◆", "Alpha", "ON", "", MINT)]);
    assert!(screen(&mut m, 90, 16).contains(tr("acct.revoke")));
    let button = m
        .hits
        .iter()
        .find(|x| matches!(x.1, Hit::Action(0)))
        .unwrap()
        .0;
    m.mouse(
        MouseEvent {
            kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
            column: button.x,
            row: button.y,
            modifiers: crossterm::event::KeyModifiers::NONE,
        },
        Rect::new(0, 0, 90, 16),
        &Status::default(),
    );
    assert!(m.take_popup().is_some());
    m.answer(false);
    m.rows[0].hidden.push("revoke");
    for (w, h) in [(12, 4), (36, 8), (68, 10), (100, 23)] {
        assert!(!screen(&mut m, w, h).contains(tr("acct.revoke")));
        m.input(Enter);
        assert!(m.take_popup().is_none());
    }
}
#[test]
fn inline_output_preserves_context_and_scrolls_without_changing_selection() {
    let old = preferences();
    for lang in ["fr", "en"] {
        let mut p = old.clone();
        p.language = Some(lang);
        use_snapshot(p);
        let mut m = Manager::<Sample>::new();
        let mut c = Card::new("docker", "●", "docker", "active", "docker.service", MINT);
        c.commands = Some(vec![
            Action("info", "mgr.info"),
            Action("logs", "common.logs"),
        ]);
        m.install(vec![c]);
        m.input(Enter);
        screen(&mut m, 100, 18);
        m.input(Down);
        let (tx, rx) = mpsc::channel();
        m.work = Some(rx);
        m.input(Up);
        tx.send(Ok(Page::Report(
            (0..60).map(|i| format!("log-{i}")).collect(),
        )))
        .unwrap();
        m.poll();
        assert!(!m.busy());
        std::thread::sleep(std::time::Duration::from_millis(180));
        m.poll();
        assert!(!m.pending());
        for (w, h) in [(12, 4), (36, 7), (68, 10), (100, 18)] {
            m.input(Home);
            let text = screen(&mut m, w, h);
            assert!(text.contains("▾") && text.contains("log-0"), "{text}");
            if w == 100 {
                assert!(
                    text.contains("docker.service")
                        && text.contains(tr("mgr.info"))
                        && text.contains(tr("panel.collapse"))
                );
            }
            m.input(End);
            assert!(screen(&mut m, w, h).contains("log-59"));
            assert_eq!(m.list.idx, 1);
        }
        let hit = m
            .hits
            .iter()
            .find(|x| matches!(x.1, Hit::Action(1)))
            .unwrap()
            .0;
        for offset in [1, 0] {
            m.mouse(
                MouseEvent {
                    kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
                    column: hit.x + 3,
                    row: hit.y + offset,
                    modifiers: crossterm::event::KeyModifiers::NONE,
                },
                Rect::new(0, 0, 100, 18),
                &Status::default(),
            );
            assert_eq!(m.report.is_some(), offset == 1);
        }
        assert_eq!(m.target.as_deref(), Some("docker"));
        m.report = Some(Report::inline(vec![]));
        m.input(Enter);
        assert!(m.report.is_none() && !m.pending());
    }
    use_snapshot(old);
}
struct Sample;
impl Model for Sample {
    const TITLE: &'static str = "app.accounts";
    const HEADER: &'static str = "acct.header";
    fn field(verb: &str) -> Option<&'static str> {
        (verb == "password").then_some("acct.secret")
    }
    fn secret(verb: &str) -> bool {
        verb == "password"
    }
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
    for _ in 0..6000 {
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

#[test]
fn passwords_require_matching_input_before_confirmation() {
    let mut m = Manager::<Sample>::new();
    m.choose(Action("password", "acct.password"));
    m.paste("temporary-pass");
    m.input(Enter);
    assert!(m.value.is_empty() && m.take_popup().is_none());
    m.paste("not-matching");
    m.input(Enter);
    assert!(m.take_popup().is_some() && m.value.is_empty() && !m.editing());
    assert!(!m.pending());
    m.choose(Action("password", "acct.password"));
    m.paste("no\nmultiline");
    assert!(!m.editing() && m.value.is_empty());
}
