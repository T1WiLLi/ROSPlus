use super::*;
impl<M: Model> Manager<M> {
    pub(super) fn input(&mut self, k: KeyCode) {
        if self.work.is_some() {
            if self.target.is_none() {
                self.list.navigate(k);
            }
            return;
        }
        if let Some(report) = &mut self.report {
            match k {
                Esc | Backspace | Left | Enter | Tab | BackTab => {
                    self.report = None;
                    if self
                        .target
                        .as_deref()
                        .is_some_and(|id| M::direct(id).is_some())
                    {
                        self.reset();
                        self.run("list");
                    }
                }
                Char('r') => {
                    self.reset();
                    self.run("list");
                }
                _ => report.scroll(k),
            }
            return;
        }
        if self.action.is_some() || self.filter {
            let field = self.action.is_some();
            let text = if field {
                &mut self.value
            } else {
                &mut self.query
            };
            match k {
                Esc => {
                    self.repeat = None;
                    text.clear();
                    self.action = None;
                    self.filter = false;
                    if field
                        && self
                            .target
                            .as_deref()
                            .is_some_and(|id| M::direct(id).is_some())
                    {
                        self.reset();
                    }
                }
                Enter => {
                    if field {
                        self.confirm()
                    } else {
                        self.filter = false
                    }
                    return;
                }
                Backspace => {
                    text.pop();
                }
                Char(c) if !c.is_control() && text.len() < if field { 2048 } else { 64 } => {
                    text.push(c)
                }
                _ => {}
            }
            if !field {
                self.search()
            }
            return;
        }
        if let (Some(id), Char(n @ '1'..='9')) = (&self.target, k) {
            let i = n as usize - '1' as usize;
            if i < M::tabs(id).len() {
                self.section = i;
                self.list = ListState::default();
                return;
            }
        }
        if self.columns == 2 {
            if let Some(id) = &self.target {
                let idx = self.list.idx;
                let len = self.actions(id).len();
                match k {
                    Left if idx % 2 == 1 => {
                        self.list.idx -= 1;
                        return;
                    }
                    Right => {
                        if idx % 2 == 0 && idx + 1 < len {
                            self.list.idx += 1
                        }
                        return;
                    }
                    Down | Up => {
                        if k == Down && idx + 2 < len {
                            self.list.idx += 2
                        } else if k == Up && idx >= 2 {
                            self.list.idx -= 2
                        }
                        return;
                    }
                    _ => {}
                }
            }
        }
        self.list.notice.clear();
        match k {
            Char('r') => {
                self.reset();
                self.run("list")
            }
            Tab | BackTab if self.target.is_some() => self.reset(),
            Tab if self
                .selected_card()
                .is_some_and(|c| M::direct(&c.id).is_none()) =>
            {
                self.input(Right)
            }
            Esc | Backspace | Left => {
                if self.target.is_some() {
                    self.reset();
                    if self.stay {
                        self.run("list")
                    }
                } else {
                    self.query.clear();
                    self.search()
                }
            }
            Char('/') if self.target.is_none() => self.filter = true,

            Char('+') if self.target.is_none() => {
                if let Some(a) = M::extra() {
                    self.choose(a)
                }
            }
            Enter | Right => {
                if let Some(id) = &self.target {
                    if let Some(a) = self.actions(id).get(self.list.idx) {
                        self.choose(a.clone())
                    }
                } else if let Some(&i) = self.shown.get(self.list.idx) {
                    let id = self.rows[i].id.clone();
                    self.previous = self.list.idx;
                    self.target = Some(id.clone());
                    self.list = ListState::default();
                    if let Some(a) = M::direct(&id) {
                        self.choose(a);
                        if self.action.is_none() && self.work.is_none() {
                            self.reset()
                        }
                    }
                }
            }
            _ => self.list.navigate(k),
        }
    }
}
