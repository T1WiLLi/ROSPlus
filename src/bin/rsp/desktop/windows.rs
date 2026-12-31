use super::*;
pub(super) struct Win {
    pub(super) id: usize,
    pub(super) kind: usize,
    pub(super) rect: Rect,
    pub(super) max: bool,
    pub(super) mini: bool,
    pub(super) view: Box<dyn UiApplication>,
}

impl Win {
    fn fit(&mut self, a: Rect) {
        let (w, h) = self.view.preferred(a.width);

        let (w, h) = (w.max(12).min(a.width), h.max(6).min(a.height));
        let r = self.rect;
        if (r.width, r.height) == (w, h) {
            return;
        }
        let x = (r.x + r.width / 2).saturating_sub(w / 2);
        let y = (r.y + r.height / 2).saturating_sub(h / 2);
        self.rect = bounded(Rect::new(x, y, w, h), a)
    }

    pub(super) fn area(&self, a: Rect) -> Rect {
        if self.max {
            a
        } else {
            bounded(self.rect, a)
        }
    }
    pub(super) fn title(&self) -> String {
        if APPS[self.kind].multiple {
            format!("{} · {}", self.view.label(), self.id)
        } else {
            self.view.label().into()
        }
    }
}
impl Desk {
    pub(super) fn matches(&self) -> Vec<usize> {
        let norm = |s: &str| s.to_lowercase().replace(['é', 'è', 'ê'], "e");
        let q = norm(&self.query);
        (0..APPS.len())
            .filter(|&i| norm(name(i)).contains(&q) || APPS[i].keywords.contains(&q))
            .collect()
    }
    pub(super) fn item_rect(&self, n: usize, mut r: Rect, a: Rect) -> Rect {
        if let Some((x, y)) = self.positions[n].or_else(|| apps::position(n)) {
            r.x = a.x.saturating_add(x);
            r.y = a.y.saturating_add(y)
        }
        bounded(
            r,
            Rect::new(
                a.x,
                a.y,
                a.width,
                a.height - u16::from(apps::hints() && a.height >= 20),
            ),
        )
    }
    pub(super) fn active(&self) -> Option<usize> {
        self.wins.iter().rposition(|w| !w.mini)
    }
    pub(super) fn index(&self, id: usize) -> Option<usize> {
        self.wins.iter().position(|w| w.id == id)
    }
    pub(super) fn focus(&mut self, id: usize) {
        if let Some(i) = self.index(id) {
            let mut w = self.wins.remove(i);
            w.mini = false;
            self.wins.push(w);
        }
    }
    pub(super) fn open(&mut self, kind: usize, a: Rect) {
        if !APPS[kind].multiple {
            if let Some(w) = self.wins.iter().find(|w| w.kind == kind) {
                return self.focus(w.id);
            }
        }
        self.launch(kind, APPS[kind].launch, a);
    }
    pub(super) fn launch(
        &mut self,
        kind: usize,
        launch: impl FnOnce() -> crate::plugins::Launch,
        a: Rect,
    ) {
        if self.wins.len() >= 12 {
            self.notice = tr("common.12_windows_maximum").into();
            return;
        }
        let n = self.wins.len() as u16;
        let mut view = match launch() {
            Ok(v) => v,
            Err(e) => {
                self.modal = Some((
                    0,
                    crate::plugins::popup::Popup::error(format!("{} · {e}", tr("error.open"))),
                ));
                return;
            }
        };
        // Content changes after launch scroll within the same window.
        let (width, height) = view.preferred(a.width);
        let (width, height) = (width.max(12).min(a.width), height.max(6).min(a.height));
        let r = bounded(
            Rect::new(
                a.x + (a.width - width) / 2 + 2 * (n % 4),
                a.y + (a.height - height) / 2 + n % 3,
                width,
                height,
            ),
            a,
        );
        self.wins.push(Win {
            id: self.next,
            kind,
            rect: r,
            max: false,
            mini: false,
            view,
        });
        self.next += 1;
    }
    pub(super) fn tile(&mut self, a: Rect) {
        let total = self.wins.iter().filter(|w| !w.mini).count() as u16;
        if total == 0 {
            return;
        }
        let cols = if total == 1 {
            1
        } else if total <= 4 {
            2
        } else {
            3
        };
        let rows = total.div_ceil(cols);
        if a.width / cols < 26 || a.height / rows < 8 {
            self.notice = tr("common.enlarge_the_terminal_to_tile").into();
            return;
        }
        for (i, w) in self.wins.iter_mut().filter(|w| !w.mini).enumerate() {
            let i = i as u16;
            let row = i / cols;
            let col = i % cols;
            let cnt = cols.min(total - row * cols);
            let x = col * a.width / cnt;
            let y = row * a.height / rows;
            w.rect = Rect::new(
                a.x + x,
                a.y + y,
                (col + 1) * a.width / cnt - x,
                (row + 1) * a.height / rows - y,
            );
            w.max = false;
        }
    }
    pub(super) fn command(&mut self, c: Cmd, a: Rect) -> bool {
        self.preview = None;
        self.keyboard = false;
        let old = self.menu.take();
        self.drag = None;
        self.notice.clear();
        match c {
            Cmd::Notify(act) => self.notification_action(act, a),
            Cmd::Item(_, k) | Cmd::Open(k) => self.open(k, a),
            Cmd::Focus(id) => self.focus(id),
            Cmd::Task(id) => {
                if self.active().is_some_and(|i| self.wins[i].id == id) {
                    self.command(Cmd::Hide(id), a);
                } else {
                    self.focus(id)
                }
            }
            Cmd::Hide(id) => {
                if let Some(i) = self.index(id) {
                    self.wins[i].mini = true
                }
            }
            Cmd::Close(id) => self.wins.retain_mut(|w| w.id != id || !w.view.close()),
            Cmd::Fit(id) => {
                self.focus(id);
                if let Some(i) = self.index(id) {
                    let w = &mut self.wins[i];
                    w.max = false;
                    w.fit(a)
                }
            }
            Cmd::Zoom(id) => {
                self.focus(id);
                if let Some(i) = self.index(id) {
                    self.wins[i].max = !self.wins[i].max
                }
            }
            Cmd::Desktop => {
                let hide = self.active().is_some();
                for w in &mut self.wins {
                    w.mini = hide
                }
            }
            Cmd::Tiles => self.tile(a),
            Cmd::Help => self.menu = Some(Menu::Help),
            Cmd::Search => {
                self.query.clear();
                self.selected = 0;
                self.menu = Some(Menu::Search)
            }
            Cmd::Start => {
                self.profile = profile();
                if old != Some(Menu::Start) {
                    self.menu = Some(Menu::Start)
                }
            }
            Cmd::Calendar | Cmd::Today | Cmd::Next | Cmd::Prev => {
                self.month = match c {
                    Cmd::Next => self.month + 1,
                    Cmd::Prev => self.month - 1,
                    _ => 0,
                };
                self.menu = Some(Menu::Calendar)
            }
            Cmd::Power => self.menu = Some(Menu::Power),
            Cmd::Quit => {
                if old == Some(Menu::Quit) || self.wins.is_empty() {
                    return false;
                }
                self.menu = Some(Menu::Quit)
            }
            Cmd::Mouse => {
                self.mouse = !self.mouse;
                self.hover = None;
                if self.mouse {
                    let _ = execute!(stdout(), EnableMouseCapture);
                } else {
                    let _ = execute!(stdout(), DisableMouseCapture);
                }
            }
            Cmd::Cancel => {}
        }
        true
    }
}
