use super::*;
use crossterm::event::KeyCode::*;
use ratatui::{backend::TestBackend, Terminal};
#[test]
fn categories_and_dropdown_fit_without_writing_on_cancel() {
    let mut view = Settings::default();
    let old = preferences();
    let mut ids = GROUPS
        .iter()
        .flat_map(|group| group.iter().copied())
        .collect::<Vec<_>>();
    ids.sort();
    assert_eq!(ids, (0..22).collect::<Vec<_>>());
    for lang in ["en", "fr"] {
        let mut p = old.clone();
        p.language = Some(lang);
        use_snapshot(p);
        for (w, h) in [(12, 4), (36, 7), (55, 11), (78, 19)] {
            let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
            for group in 0..GROUPS.len() {
                assert_eq!(view.group, group);
                t.draw(|f| view.render(f, f.area())).unwrap();
                if group == 0 {
                    view.input(Enter);
                    view.input(Down);
                    t.draw(|f| view.render(f, f.area())).unwrap();
                    view.input(Esc);
                    assert!(view.dropdown.is_none());
                    assert_eq!(preferences().theme, old.theme);
                }
                view.input(Tab)
            }
        }
    }
    use_snapshot(old)
}
