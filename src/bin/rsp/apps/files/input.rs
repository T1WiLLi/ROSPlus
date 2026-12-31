use super::actions::Action;
use super::*;
use crossterm::event::{
    KeyCode::*,
    KeyModifiers, MouseButton,
    MouseEventKind::{Down as Press, ScrollDown, ScrollUp},
};
use std::time::Duration;
impl Files {
    fn history(&mut self, back: bool) {
        let path = if back {
            self.back.last()
        } else {
            self.forward.last()
        };
        if let Some(p) = path {
            self.visit(p.clone(), if back { -1 } else { 1 })
        }
    }
    fn address(&mut self) {
        self.address.clear();
        self.mode = Mode::Address
    }
    fn parent(&mut self) {
        if let Some(p) = self.path.parent() {
            self.visit(p.to_owned(), 0)
        }
    }
    pub(super) fn input(&mut self, k: KeyEvent) {
        if let Some((_, report)) = &mut self.report {
            match k.code {
                Esc | Backspace | Left => self.report = None,
                _ => report.scroll(k.code),
            }
            return;
        }
        match self.mode {
            Mode::Menu => return self.menu_key(k.code),
            Mode::Address | Mode::Filter => {
                let address = self.mode == Mode::Address;
                let text = if address {
                    &mut self.address
                } else {
                    &mut self.query
                };
                match k.code {
                    Esc => {
                        text.clear();
                        self.mode = Mode::Browse
                    }
                    Enter => {
                        self.mode = Mode::Browse;
                        if address {
                            let base = if self.path.as_os_str().is_empty() {
                                &self.places[0].1
                            } else {
                                &self.path
                            };
                            let path = base.join(&*text);
                            self.visit(path, 0)
                        }
                        return;
                    }
                    Backspace => {
                        text.pop();
                    }
                    Char(c) if !c.is_control() && text.len() < 1024 => text.push(c),
                    _ => {}
                }
                if !address {
                    self.filter()
                }
                return;
            }
            _ => {}
        }
        self.list.notice.clear();
        self.last = None;
        match k.code {
            Char('l') if k.modifiers.contains(KeyModifiers::CONTROL) => self.address(),
            Char('r') => self.refresh(),
            Char('/') => self.mode = Mode::Filter,
            Esc => {
                self.query.clear();
                self.filter()
            }
            Char('h') => self.act(Action::Hidden),
            Char('s') => self.act(Action::Sort),
            Char('p') => self.act(Action::Pin),
            Char('i') => self.act(Action::Details),
            Char('y') => self.act(Action::Copy),
            Char('*') => self.act(Action::Pins),
            Char('m') => self.show_menu(None, false),
            Left if k.modifiers.contains(KeyModifiers::ALT) => self.history(true),
            Right if k.modifiers.contains(KeyModifiers::ALT) => self.history(false),
            Backspace | Left => self.parent(),
            Enter if self.selected().is_some_and(|e| e.dir) => self.open(false),
            Enter | Char('o') => self.show_menu(None, true),
            _ => self.list.navigate(k.code),
        }
    }
    pub(super) fn pointer(&mut self, e: MouseEvent, r: Rect) {
        if r.height < 4 || r.width < 12 || (r.height == 4 && self.report.is_none()) {
            return;
        }
        let (x, y) = (e.column, e.row);
        let left = e.kind == Press(MouseButton::Left);
        let right = e.kind == Press(MouseButton::Right);
        if let Some(menu) = &mut self.menu {
            match e.kind {
                ScrollUp => self.menu_key(Up),
                ScrollDown => self.menu_key(Down),
                _ if left => {
                    if let Some(action) = menu.hover(r, x, y) {
                        self.act(action)
                    } else {
                        self.dismiss()
                    }
                }
                _ if right => self.dismiss(),
                _ if e.kind == crossterm::event::MouseEventKind::Moved => {
                    menu.hover(r, x, y);
                }
                _ => {}
            }
            return;
        }
        if let Some((_, report)) = &mut self.report {
            match e.kind {
                ScrollUp => report.scroll(Up),
                ScrollDown => report.scroll(KeyCode::Down),
                _ if left && y == r.y => self.report = None,
                _ if left && y == r.bottom() - 1 => report.scroll(if x < r.x + r.width / 2 {
                    PageUp
                } else {
                    PageDown
                }),
                _ => {}
            }
            return;
        }
        if !(left || right || matches!(e.kind, ScrollUp | ScrollDown)) {
            return;
        }
        let (side, main) = self.panels(r);
        self.list.notice.clear();
        if matches!(e.kind, ScrollUp | ScrollDown) {
            self.last = None;
            self.list
                .navigate(if e.kind == ScrollUp { Up } else { Down });
            return;
        }
        self.mode = Mode::Browse;
        let point = Some(Position::new(x - r.x, y - r.y));
        let in_main = main.contains((x, y).into());
        let row = in_main && y >= main.y + 2 && y < main.bottom() - 1;
        if row {
            let i = self.list.top + (y - main.y - 2) as usize;
            if i < self.shown.len() {
                let double = self
                    .last
                    .is_some_and(|(j, t)| j == i && t.elapsed() < Duration::from_millis(450));
                self.list.idx = i;
                self.last = Some((i, Instant::now()));
                if right {
                    self.show_menu(point, true)
                } else if double {
                    self.last = None;
                    if self.selected().is_some_and(|e| e.dir) {
                        self.open(false)
                    } else {
                        self.show_menu(point, true)
                    }
                }
                return;
            }
        }
        self.last = None;
        if right || (y == r.y && x >= r.right() - 3) {
            self.show_menu(point, false)
        } else if y == r.y {
            match (x - r.x) / 3 {
                0 => self.history(true),
                1 => self.history(false),
                2 => self.parent(),
                3 => self.refresh(),
                4 if r.width >= 24 => self.act(Action::Pins),
                _ => self.address(),
            }
        } else if side.contains((x, y).into()) && y > side.y {
            if let Some((_, p)) = self.places.get((y - side.y - 1) as usize) {
                self.visit(p.clone(), 0)
            }
        } else if in_main {
            if y == main.y {
                if x >= main.right().saturating_sub(14) && main.width >= 30 && !self.pinned() {
                    self.act(Action::Hidden)
                } else {
                    self.mode = Mode::Filter
                }
            } else if y == main.y + 1 {
                if self.options.sort_size != (x >= main.right().saturating_sub(11)) {
                    self.act(Action::Sort)
                }
            } else if let Some(key) = self.list.click(e, main, Null, Null) {
                self.list.navigate(key)
            }
        }
    }
}
