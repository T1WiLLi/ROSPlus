use super::*;
use ratatui::backend::TestBackend;
fn render(d: &mut Desk, s: &Status, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| d.draw(f, s)).unwrap();
    t.backend()
        .buffer()
        .content
        .chunks(w as usize)
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}
fn mouse(x: u16, y: u16, k: MouseEventKind) -> MouseEvent {
    MouseEvent {
        kind: k,
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}
#[test]
fn power_menu_fits_its_two_actions() {
    let mut d = Desk::default();
    let mut t = Terminal::new(TestBackend::new(80, 24)).unwrap();
    t.draw(|f| d.popup(f, f.area(), Menu::Power)).unwrap();
    let rows: Vec<_> = t
        .backend()
        .buffer()
        .content
        .chunks(80)
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(rows.len(), 4);
    assert!(rows[1].contains(tr("common.power_controls")));
    assert!(rows[2].contains(tr("common.sign_out")));
}
#[test]
fn window_controls() {
    let mut d = Desk::default();
    let s = Status::default();
    let a = areas(Rect::new(0, 0, 100, 30)).0;
    render(&mut d, &s, 100, 30);
    d.mouse(mouse(6, 10, MouseEventKind::Down(MouseButton::Left)), a, &s);
    assert!(d.wins.is_empty());
    d.mouse(mouse(6, 10, MouseEventKind::Up(MouseButton::Left)), a, &s);
    assert_eq!(d.wins.len(), 1);
    render(&mut d, &s, 100, 30);
    let r = d.wins[0].rect;
    d.mouse(
        mouse(r.x + 10, r.y, MouseEventKind::Down(MouseButton::Left)),
        a,
        &s,
    );
    d.mouse(mouse(0, 0, MouseEventKind::Drag(MouseButton::Left)), a, &s);
    d.mouse(mouse(0, 0, MouseEventKind::Up(MouseButton::Left)), a, &s);
    assert_eq!(d.wins[0].rect.x, 0);
    render(&mut d, &s, 100, 30);
    d.mouse(
        mouse(4, a.y, MouseEventKind::Down(MouseButton::Left)),
        a,
        &s,
    );
    assert!(d.wins[0].mini);
    d.command(Cmd::Task(1), a);
    assert!(!d.wins[0].mini);
    d.command(Cmd::Zoom(1), a);
    assert_eq!(d.wins[0].area(a), a);
    d.command(Cmd::Close(1), a);
    assert!(d.wins.is_empty());
}
#[test]
fn desktop_layout() {
    let mut d = Desk::default();
    let s = Meter::default().sample();
    println!("{}", render(&mut d, &s, 100, 28));
    for (w, h) in [(54, 15), (59, 17), (80, 24), (128, 36), (180, 60)] {
        let a = areas(Rect::new(0, 0, w, h)).0;
        for menu in [
            None,
            Some(Menu::Help),
            Some(Menu::Calendar),
            Some(Menu::Quit),
            Some(Menu::Start),
            Some(Menu::Search),
        ] {
            d.menu = menu;
            let output = render(&mut d, &s, w, h);
            assert!(output.contains("Profil"));
        }
        d.menu = None;
        for i in [2, 3, 6, 5, 7, 8, 9, 10] {
            d.open(i, a);
            render(&mut d, &s, w, h);
        }
        d.tile(a);
        render(&mut d, &s, w, h);
        d.wins.clear();
    }
}

#[test]
fn find_and_snap() {
    let mut d = Desk::default();
    let s = Status::default();
    let a = Rect::new(0, 0, 101, 29);
    let screen = render(&mut d, &s, 101, 30);
    assert!(screen.contains("Uptime") && screen.contains("SoC") && screen.contains("Disque libre"));
    assert!(!screen.lines().last().unwrap().contains("Terminal"));
    for k in [F(3), Char('w'), Char('i'), Enter] {
        d.key(KeyEvent::new(k, KeyModifiers::NONE), a, &s);
    }
    assert_eq!(d.wins[0].kind, 3);
    assert_eq!(d.wins[0].rect.height, 13);
    assert_eq!(snap_target(a, 100, 10), Some(Rect::new(50, 0, 51, 29)));
    assert_eq!(snap_target(a, 100, 28), Some(Rect::new(50, 14, 51, 15)));
    assert_eq!(snap_target(a, 30, 0), Some(a));
    assert_eq!(snap_target(a, 30, 8), None);
}
#[test]
fn item_drag_preview() {
    let mut d = Desk::default();
    let s = Status::default();
    let a = areas(Rect::new(0, 0, 100, 31)).0;
    render(&mut d, &s, 100, 31);
    for idx in [0, 3] {
        let r = d
            .buttons
            .iter()
            .find(|(_, c)| matches!(c,Cmd::Item(n,_) if *n==idx))
            .unwrap()
            .0;
        d.mouse(
            mouse(r.x, r.y, MouseEventKind::Down(MouseButton::Left)),
            a,
            &s,
        );
        d.mouse(
            mouse(15, 19, MouseEventKind::Drag(MouseButton::Left)),
            a,
            &s,
        );
        assert_eq!(d.positions[idx], Some((15, 19 - a.y)));
        assert!(d.wins.is_empty());
        d.drag = None;
    }
}

#[test]
fn fixed_status_and_transparent_icons() {
    let screen = Rect::new(0, 0, 100, 30);
    for pos in 0..4 {
        let (work, bar, status) = layout(screen, pos);
        assert_eq!(status.y, if pos == 1 { 29 } else { 0 });
        assert!(work.intersection(status).is_empty() && bar.intersection(status).is_empty());
    }
    let mut t = Terminal::new(TestBackend::new(16, 1)).unwrap();
    t.draw(|f| {
        for x in 0..16 {
            f.buffer_mut()[(x, 0)].set_bg(GOLD_TEST).set_symbol("▀");
        }
        icon_line(f, f.area(), "│ >_   │", PINK, false);
    })
    .unwrap();
    let cells = t.backend().buffer();
    assert_eq!(cells[(0, 0)].symbol(), "▀");
    assert_eq!(cells[(5, 0)].symbol(), "▀");
    assert_eq!(cells[(5, 0)].bg, GOLD_TEST);
    assert_eq!(cells[(6, 0)].fg, PINK);
    assert_eq!(cells[(6, 0)].bg, GOLD_TEST);
    assert_eq!(cells[(6, 0)].symbol(), ">");
}
const GOLD_TEST: Color = Color::Rgb(210, 170, 65);
#[test]
fn profile_border_preserves_wallpaper_above_and_below() {
    let mut d = Desk::default();
    let mut t = Terminal::new(TestBackend::new(48, 14)).unwrap();
    t.draw(|f| {
        fill(f, f.area(), GOLD_TEST);
        d.popup(f, f.area(), Menu::Start)
    })
    .unwrap();
    let cells = t.backend().buffer();
    for y in 0..14 {
        for x in 0..48 {
            let expected = if y == 0 || y == 13 || x == 0 || x == 47 {
                GOLD_TEST
            } else {
                FACE
            };
            assert_eq!(cells[(x, y)].bg, expected);
        }
    }
}
#[test]
fn task_context_stays_put_and_restores_minimized_window() {
    let mut d = Desk::default();
    let s = Status::default();
    let a = areas(Rect::new(0, 0, 100, 30)).0;
    d.open(3, a);
    d.command(Cmd::Hide(1), a);
    render(&mut d, &s, 100, 30);
    let task = d
        .buttons
        .iter()
        .find(|(_, c)| *c == Cmd::Task(1))
        .unwrap()
        .0;
    d.mouse(
        mouse(task.x, task.y, MouseEventKind::Down(MouseButton::Right)),
        a,
        &s,
    );
    render(&mut d, &s, 100, 30);
    let first = d.buttons[0].0;
    assert_eq!(d.buttons[0].1, Cmd::Focus(1));
    d.mouse(mouse(first.x + 1, first.y, MouseEventKind::Moved), a, &s);
    render(&mut d, &s, 100, 30);
    assert_eq!(d.buttons[0].0, first);
    d.key(Enter.into(), a, &s);
    assert!(!d.wins[0].mini);
}
#[test]
fn labels_keep_one_color_across_light_and_dark_pixels() {
    let mut t = Terminal::new(TestBackend::new(8, 2)).unwrap();
    t.draw(|f| {
        for y in 0..2 {
            for x in 0..8 {
                let bg = if x % 2 == 0 { GOLD_TEST } else { INK };
                f.buffer_mut()[(x, y)].set_bg(bg);
            }
            icon_line(f, Rect::new(0, y, 8, 1), "Réglages", TEXT, y == 1);
        }
    })
    .unwrap();
    let cells = t.backend().buffer();
    for x in 0..8 {
        assert_eq!(cells[(x, 0)].fg, TEXT);
        assert_eq!(cells[(x, 1)].fg, Color::White);
        for y in 0..2 {
            let cell = &cells[(x, y)];
            assert_eq!(cell.bg, if x % 2 == 0 { GOLD_TEST } else { INK });
            assert!(!cell.modifier.contains(ratatui::style::Modifier::UNDERLINED));
        }
    }
}
#[test]
fn fit_respects_manual_size_and_available_work_area() {
    struct Growing;
    impl crate::core::program::Program for Growing {
        fn label(&self) -> &'static str {
            "Test"
        }
    }
    impl UiApplication for Growing {
        fn dimensions(&self) -> (u16, u16) {
            (95, 27)
        }
        fn draw(&mut self, _: &mut Frame, _: Rect, _: &Status) {}
    }
    let mut d = Desk::default();
    let a = areas(Rect::new(0, 0, 80, 24)).0;
    d.open(5, a);
    let initial = d.wins[0].rect;
    d.wins[0].view = Box::new(Growing);
    render(&mut d, &Status::default(), 80, 24);
    assert_eq!(d.wins[0].rect, initial);
    d.command(Cmd::Fit(1), a);
    assert_eq!(d.wins[0].rect, a);
    render(&mut d, &Status::default(), 120, 40);
    assert_eq!(d.wins[0].rect, a);
}
