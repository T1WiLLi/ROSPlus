use super::*;
#[test]
fn single_line_preview_fits_natural_size() {
    use ratatui::backend::TestBackend;
    let mut app = explorer();
    settle(&mut app);
    app.files = vec![Entry {
        path: "test".into(),
        name: "test".into(),
        size: 6,
        modified: String::new(),
        dir: false,
        regular: true,
    }];
    app.filter();
    app.report = Some(("sample".into(), Report::new(vec!["sample".into()])));
    let (w, h) = app.preferred(80);
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| app.render(f, f.area().inner(Margin::new(1, 1))))
        .unwrap();
    assert!(term
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect::<String>()
        .contains("sample"));
}
#[test]
fn cat_reads_spaces_and_filters_control_codes() {
    let path = std::env::temp_dir().join(format!("rsp file {} ; $HOME", std::process::id()));
    use std::io::Write;
    let mut file = fs::File::create_new(&path).unwrap();
    file.write_all(b"line\n\x1b[33mtest").unwrap();
    let data = cat(&path);
    fs::remove_file(path).unwrap();
    assert_eq!(data.unwrap(), ["line", "[33mtest"]);
    assert!(checked(Path::new("/proc/version")).is_err())
}

#[test]
fn right_click_directory_defers_open_and_copies_correct_path() {
    use crossterm::event::{KeyModifiers, MouseButton, MouseEventKind};
    let mut app = explorer();
    settle(&mut app);
    let r = Rect::new(4, 2, 36, 7);
    app.files = vec![Entry::new(
        "/tmp".into(),
        Some(fs::metadata("/tmp").unwrap()),
    )];
    app.filter();
    let original = app.path.clone();
    app.pointer(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Right),
            column: r.right() - 1,
            row: r.y + 3,
            modifiers: KeyModifiers::NONE,
        },
        r,
    );
    assert_eq!(app.path, original);
    assert!(app.editing());
    app.input(KeyCode::Char('y').into());
    assert!(matches!(app.take_request(),Some(Request::Copy(path)) if path=="/tmp"));
    app.input(KeyCode::Char('o').into());
    app.input(KeyCode::Esc.into());
    assert_eq!(app.path, original);
    assert!(!app.editing());
}

#[test]
fn pinned_entries_remain_accessible_and_menu_fits_at_small_sizes() {
    use ratatui::backend::TestBackend;
    let mut app = explorer();
    settle(&mut app);
    app.pins = vec!["/tmp/.rsp-missing-entry".into(), "/tmp".into()];
    app.visit(PathBuf::new(), 0);
    settle(&mut app);
    assert_eq!(app.shown.len(), 2);
    app.list.idx = 1;
    app.show_menu(Some(Position::new(44, 12)), true);
    for (w, h) in [(26, 5), (54, 11), (86, 20)] {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| app.render(f, f.area())).unwrap();
        let text = term
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        assert!(text.contains(tr("files.unpin")));
    }
}
fn settle(app: &mut Files) {
    for _ in 0..1500 {
        app.poll();
        if !app.pending() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("Directory worker timed out")
}
#[test]
fn cancellation_drops_stale_directory_results() {
    let mut app = explorer();
    app.key(KeyCode::Esc.into(), &Status::default());
    assert!(!app.pending());
    app.visit("/tmp".into(), 0);
    settle(&mut app);
    assert_eq!(app.path, PathBuf::from("/tmp"));
}
