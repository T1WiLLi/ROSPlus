use super::*;

impl Desk {
    pub(super) fn key(&mut self, k: KeyEvent, a: Rect, s: &Status) -> bool {
        if k.kind == KeyEventKind::Release {
            return true;
        }
        if self.menu == Some(Menu::Notifications) {
            return self.notification_key(k.code, a);
        }
        let id = self.active().map(|i| self.wins[i].id);
        if let Some(Menu::Context(id, ..)) = self.menu {
            let actions = self.window_actions(id);
            let n = actions.len();
            match k.code {
                Enter => return self.command(actions[self.selected].1, a),
                Up | BackTab => self.selected = (self.selected + n - 1) % n,
                Down | Tab => self.selected = (self.selected + 1) % n,
                _ => return self.command(Cmd::Cancel, a),
            }
            self.hover = None;
            self.keyboard = true;
            return true;
        }
        if self.menu == Some(Menu::Search) {
            self.hover = None;
            let found = self.matches();
            let cols = super::launcher::columns(a);
            let cols = if found.len() <= cols { 1 } else { cols };
            let n = found.len().max(1);
            match k.code {
                Esc => self.menu = None,
                Enter => {
                    if let Some(&i) = found.get(self.selected) {
                        return self.command(Cmd::Open(i), a);
                    }
                }
                Left | BackTab => self.selected = (self.selected + n - 1) % n,
                Right | Tab => self.selected = (self.selected + 1) % n,
                Up => {
                    self.selected = if self.selected >= cols {
                        self.selected - cols
                    } else {
                        (self.selected % cols + (n - 1) / cols * cols).min(n - 1)
                    }
                }
                Down => {
                    self.selected = if self.selected + cols < n {
                        self.selected + cols
                    } else {
                        self.selected % cols
                    }
                }
                Home => self.selected = 0,
                End => self.selected = n - 1,
                Backspace => {
                    self.query.pop();
                    self.selected = 0
                }
                Char(c) if !c.is_control() && self.query.len() < 36 => {
                    self.query.push(c);
                    self.selected = 0
                }
                _ => {}
            }
            return true;
        }
        if self.menu.is_some() {
            let c = match (self.menu, k.code) {
                (Some(Menu::Quit), Enter | Char('o' | 'y')) => Cmd::Quit,
                (Some(Menu::Calendar), Left) => Cmd::Prev,
                (Some(Menu::Calendar), Right) => Cmd::Next,
                (Some(Menu::Start), Char(n @ '1'..='9'))
                    if (n as usize - '1' as usize) < APPS.len() =>
                {
                    Cmd::Open(n as usize - '1' as usize)
                }
                (Some(Menu::Start), Char('s')) => Cmd::Open(6),
                (Some(Menu::Start), Char('m')) => Cmd::Open(5),
                (Some(Menu::Start), Char('/')) => Cmd::Search,
                (Some(Menu::Power), Char('q')) => Cmd::Quit,
                _ => Cmd::Cancel,
            };
            return self.command(c, a);
        }
        let cmd = match k.code {
            F(1) => Some(Cmd::Help),
            F(2) => Some(Cmd::Open(0)),
            F(3) => Some(Cmd::Search),
            F(4) => id.map(Cmd::Close),
            F(5) => Some(Cmd::Desktop),
            F(6) => {
                let n = self.wins.len();
                if n > 0 {
                    Some(Cmd::Focus(self.wins[0].id))
                } else {
                    None
                }
            }
            F(7) => Some(Cmd::Tiles),
            F(8) => id.map(Cmd::Hide),
            F(9) => id.map(Cmd::Zoom),
            F(10) => Some(Cmd::Mouse),
            F(11) => Some(Cmd::Notify(inbox::Action::Toggle)),
            F(12) => Some(Cmd::Quit),
            _ => None,
        };
        if let Some(c) = cmd {
            return self.command(c, a);
        }
        self.notice.clear();
        if let Some(i) = self.active() {
            let app = &mut self.wins[i].view;
            if k.modifiers.contains(KeyModifiers::ALT) && k.code == Char('v') {
                app.paste(&self.clip)
            } else if k.code == Char('q') && !app.editing() {
                return self.command(Cmd::Close(self.wins[i].id), a);
            } else {
                app.key(k, s)
            }
            return true;
        }
        match k.code {
            Char(n @ '1'..='9') if (n as usize - '1' as usize) < APPS.len() => {
                self.open(n as usize - '1' as usize, a)
            }
            Char('0') if APPS.len() >= 10 => self.open(9, a),
            Char('q') => return self.command(Cmd::Quit, a),
            Char('t') => self.open(0, a),
            Char('c') => self.menu = Some(Menu::Calendar),
            Char('n') => return self.command(Cmd::Notify(inbox::Action::Toggle), a),
            Char('/') => return self.command(Cmd::Search, a),
            Right | Tab | Down | Left | BackTab | Up => {
                let forward = matches!(k.code, Right | Tab | Down);
                self.selected = if self.keyboard {
                    (self.selected + if forward { 1 } else { APPS.len() - 1 }) % APPS.len()
                } else if forward {
                    0
                } else {
                    APPS.len() - 1
                };
                self.keyboard = true
            }
            Esc => self.keyboard = false,
            Enter if self.keyboard => self.open(self.selected, a),
            _ => {}
        }
        true
    }
}
