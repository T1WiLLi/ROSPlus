use super::*;
use crossterm::event::MouseButton;
impl<M: Model> Manager<M> {
    pub(super) fn handle_mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        if !r.contains((e.column, e.row).into()) {
            return;
        }
        if matches!(
            e.kind,
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp
        ) && self.report.is_none()
            && !self.editing()
            && !self.busy()
        {
            let detail =
                r.width >= 68 && r.height >= 10 && e.column >= r.x + (r.width / 3).clamp(23, 36);
            if detail
                && self.target.is_none()
                && self
                    .selected_card()
                    .is_some_and(|c| M::direct(&c.id).is_none())
            {
                self.input(Right);
                if let Some(id) = &self.target {
                    self.list
                        .viewport(self.actions(id).len(), r.height.saturating_sub(8) as usize);
                }
            } else if !detail && self.target.is_some() && r.width >= 68 && r.height >= 10 {
                self.reset();
                self.list
                    .viewport(self.shown.len(), r.height.saturating_sub(3) as usize);
            }
        }
        match e.kind {
            MouseEventKind::ScrollDown => return self.input(Down),
            MouseEventKind::ScrollUp => return self.input(Up),
            MouseEventKind::Down(MouseButton::Left) => {}
            _ => return,
        }
        if self.busy() {
            return;
        }
        let Some(hit) = self
            .hits
            .iter()
            .find(|(rect, _)| rect.contains((e.column, e.row).into()))
            .map(|v| v.1)
        else {
            return;
        };
        if self.filter && !matches!(hit, Hit::Key(_)) {
            self.filter = false;
        }
        match hit {
            Hit::Key(k) => self.key(k.into(), &Status::default()),
            Hit::Nav(i) => {
                self.reset();
                self.list.idx = i;
                self.input(Enter);
            }
            Hit::Action(i) => {
                if self.report.is_some() && self.list.idx == i {
                    self.input(Enter);
                    return;
                }
                self.report = None;
                if self.target.is_none() {
                    let Some(c) = self.selected_card() else {
                        return;
                    };
                    if M::direct(&c.id).is_some() {
                        self.input(Enter);
                        return;
                    }
                    self.input(Right);
                }
                self.list.idx = i;
                self.input(Enter);
            }
        }
    }
}
