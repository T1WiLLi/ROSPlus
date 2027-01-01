use super::*;
pub(super) fn snap_target(a: Rect, x: u16, y: u16) -> Option<Rect> {
    if !apps::snap() || a.width < 2 || a.height < 2 {
        return None;
    }
    let left = x <= a.x + 1;
    let right = x >= a.right() - 2;
    let top = y <= a.y;
    let bottom = y >= a.bottom() - 1;
    if !left && !right {
        return top.then_some(a);
    }
    if a.width < 52 {
        return None;
    }
    let mid = a.x + a.width / 2;
    let half = a.y + a.height / 2;
    let (x, w) = if left {
        (a.x, mid - a.x)
    } else {
        (mid, a.right() - mid)
    };
    let (y, h) = if top && a.height >= 16 {
        (a.y, half - a.y)
    } else if bottom && a.height >= 16 {
        (half, a.bottom() - half)
    } else {
        (a.y, a.height)
    };
    Some(Rect::new(x, y, w, h))
}

impl Desk {
    pub(super) fn mouse(&mut self, e: MouseEvent, a: Rect, s: &Status) -> bool {
        let (x, y) = (e.column, e.row);
        self.hover = Some((x, y));
        self.keyboard = false;
        if self.menu == Some(Menu::Search) {
            let key = match e.kind {
                MouseEventKind::ScrollUp => Some(Up),
                MouseEventKind::ScrollDown => Some(Down),
                _ => None,
            };
            if let Some(k) = key {
                return self.key(k.into(), a, s);
            }
        }
        if self.menu == Some(Menu::Notifications) {
            match e.kind {
                MouseEventKind::ScrollUp => return self.notification_key(Up, a),
                MouseEventKind::ScrollDown => return self.notification_key(Down, a),
                _ => {}
            }
        }
        if e.kind == MouseEventKind::Moved {
            if matches!(self.menu, Some(Menu::Context(..))) {
                if let Some(index) = self.buttons.iter().position(|(r, _)| inside(*r, x, y)) {
                    self.selected = index.min(3);
                }
            } else if self.menu.is_none() {
                if let Some(i) = self.active() {
                    let body = inner(self.wins[i].area(a));
                    if inside(body, x, y) && self.wins[i].view.context_menu() {
                        self.wins[i].view.mouse(e, body, s);
                    }
                }
            }
            return true;
        }
        if matches!(
            e.kind,
            MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Up(MouseButton::Left)
        ) {
            if let Some(drag) = self.drag {
                let end = e.kind == MouseEventKind::Up(MouseButton::Left);
                match drag {
                    Drag::Item(n, kind, dx, dy, x0, y0) => {
                        if x != x0 || y != y0 || self.positions[n].is_some() {
                            let xy = (x.saturating_sub(dx + a.x), y.saturating_sub(dy + a.y));
                            self.positions[n] = Some(xy);
                            if end {
                                self.positions[n] = None;
                                if !apps::place(n, xy) {
                                    self.notice = tr("common.session_only").into()
                                }
                            }
                        } else if end {
                            return self.command(Cmd::Open(kind), a);
                        }
                    }
                    Drag::Move(id, dx, x0, y0) => {
                        if let Some(i) = self.index(id) {
                            if (x, y) != (x0, y0) || self.last_click.is_none() {
                                self.last_click = None;
                                let w = &mut self.wins[i];
                                w.max = false;
                                let grab = dx.min(w.rect.width.saturating_sub(1));
                                w.rect = bounded(
                                    Rect::new(
                                        x.saturating_sub(grab),
                                        y,
                                        w.rect.width,
                                        w.rect.height,
                                    ),
                                    a,
                                );
                                self.preview = snap_target(a, x, y);
                                if end {
                                    if let Some(target) = self.preview.take() {
                                        if target == a {
                                            w.max = true
                                        } else {
                                            w.rect = target
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Drag::Size(id) => {
                        if let Some(i) = self.index(id) {
                            self.wins[i].rect = self.wins[i].area(a);
                            let r = &mut self.wins[i].rect;
                            r.width = (x.saturating_sub(r.x) + 1).max(30).min(a.right() - r.x);
                            r.height = (y.saturating_sub(r.y) + 1).max(9).min(a.bottom() - r.y);
                        }
                    }
                    Drag::Select(id, start, _) => {
                        if let Some(i) = self.index(id) {
                            let r = inner(self.wins[i].area(a));
                            let pos = (
                                x.saturating_sub(r.x).min(r.width.saturating_sub(1)),
                                y.saturating_sub(r.y).min(r.height.saturating_sub(1)),
                            );
                            if end && start != pos {
                                {
                                    let t = &self.wins[i].view;
                                    self.clip = t.selection(start, pos);
                                    self.notice = tr("common.copied_alt_v").into()
                                }
                            } else {
                                self.drag = Some(Drag::Select(id, start, pos))
                            }
                        }
                    }
                }
                if end {
                    self.drag = None
                }
                return true;
            }
        }
        let button = self
            .buttons
            .iter()
            .rev()
            .find(|(r, _)| inside(*r, x, y))
            .map(|v| v.1);
        if self.menu.is_some() {
            if e.kind == MouseEventKind::Down(MouseButton::Left) {
                return self.command(button.unwrap_or(Cmd::Cancel), a);
            }
            return true;
        }
        if e.kind == MouseEventKind::Down(MouseButton::Left) {
            if let Some(c @ (Cmd::Open(10) | Cmd::Notify(_))) = button {
                return self.command(c, a);
            }
        }
        if e.kind == MouseEventKind::Down(MouseButton::Left)
            && !self.wins.iter().any(|w| !w.mini && inside(w.area(a), x, y))
        {
            if let Some(c) = button {
                if let Cmd::Item(idx, kind) = c {
                    if let Some((r, _)) = self.buttons.iter().find(|(_, b)| *b == c) {
                        self.drag = Some(Drag::Item(idx, kind, x - r.x, y - r.y, x, y));
                        return true;
                    }
                }
                return self.command(c, a);
            }
        }
        if let Some(i) = self
            .wins
            .iter()
            .rposition(|w| !w.mini && inside(w.area(a), x, y))
        {
            let id = self.wins[i].id;
            let r = self.wins[i].area(a);
            if matches!(e.kind, MouseEventKind::Down(_)) {
                self.focus(id);
            }
            let i = self.index(id).unwrap();
            if e.kind == MouseEventKind::Down(MouseButton::Right)
                && !(inside(inner(r), x, y) && self.wins[i].view.context_menu())
            {
                self.window_menu(id, x, y);
                return true;
            }
            if y == r.y && e.kind == MouseEventKind::Down(MouseButton::Left) {
                let d = x - r.x;
                match d {
                    1..=3 => return self.command(Cmd::Close(id), a),
                    4..=5 => return self.command(Cmd::Hide(id), a),
                    6..=7 => return self.command(Cmd::Zoom(id), a),
                    _ => {
                        if self.last_click.is_some_and(|(p, t)| {
                            p == id && t.elapsed() < Duration::from_millis(380)
                        }) {
                            self.last_click = None;
                            return self.command(Cmd::Zoom(id), a);
                        }
                        self.last_click = Some((id, Instant::now()));
                        self.drag = Some(Drag::Move(id, d, x, y));
                    }
                }
                return true;
            }
            if x >= r.right() - 2
                && y == r.bottom() - 1
                && e.kind == MouseEventKind::Down(MouseButton::Left)
                && !self.wins[i].max
            {
                self.drag = Some(Drag::Size(id));
                return true;
            }
            let body = inner(r);
            if inside(body, x, y) {
                let app = &mut self.wins[i].view;
                match e.kind {
                    MouseEventKind::Down(MouseButton::Middle) => app.paste(&self.clip),
                    MouseEventKind::Down(MouseButton::Left) if app.selectable(body, y) => {
                        let p = (x - body.x, y - body.y);
                        self.drag = Some(Drag::Select(id, p, p))
                    }
                    _ => app.mouse(e, body, s),
                }
            }
        } else if e.kind == MouseEventKind::Down(MouseButton::Right) {
            if let Some(Cmd::Task(id)) = button {
                self.window_menu(id, x, y);
                return true;
            }
            return self.command(Cmd::Start, a);
        }
        true
    }
    fn window_menu(&mut self, id: usize, x: u16, y: u16) {
        self.menu = Some(Menu::Context(id, x, y));
        self.selected = 0;
        self.drag = None;
        self.preview = None;
    }
}
