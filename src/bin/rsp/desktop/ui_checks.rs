use super::*;
use ratatui::backend::TestBackend;
#[test]
fn launcher_switches_view_and_reflows_in_both_locales() {
    let saved = apps::preferences();
    for language in ["fr", "en"] {
        let mut prefs = saved.clone();
        prefs.language = Some(language);
        prefs.hide_wallpaper = true;
        apps::use_snapshot(prefs);
        let mut d = Desk::default();
        let status = Status::default();
        let mut samples = Vec::new();
        for (width, height) in [(54, 15), (80, 24), (120, 32)] {
            let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
            let a = areas(Rect::new(0, 0, width, height)).0;
            d.key(F(3).into(), a, &status);
            term.draw(|f| d.draw(f, &status)).unwrap();
            let launch = d
                .buttons
                .iter()
                .find(|(_, cmd)| *cmd == Cmd::Open(2))
                .unwrap()
                .0;
            d.mouse(
                MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: launch.x + 1,
                    row: launch.y,
                    modifiers: KeyModifiers::NONE,
                },
                a,
                &status,
            );
            assert_eq!(d.wins[d.active().unwrap()].kind, 2);
            d.open(6, a);
            for key in [Tab, Tab, Tab, BackTab, Home, End] {
                let start = Instant::now();
                d.key(key.into(), a, &status);
                term.draw(|f| d.draw(f, &status)).unwrap();
                samples.push(start.elapsed().as_micros());
            }
            assert_eq!(d.wins[d.active().unwrap()].kind, 6);
            d.wins.clear();
        }
        samples.sort_unstable();
        println!(
            "{language}: {} in-memory desktop frames, median {} µs, max {} µs",
            samples.len(),
            samples[samples.len() / 2],
            samples.last().unwrap()
        );
    }
    apps::use_snapshot(saved)
}
