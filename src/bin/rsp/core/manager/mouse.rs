use super::*;
impl<M: Model> Manager<M> {
    pub(super) fn handle_mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        if self.work.is_some() {
            return;
        }
        if self.report.is_some() {
            match e.kind {
                MouseEventKind::ScrollDown => self.input(Down),
                MouseEventKind::ScrollUp => self.input(Up),
                MouseEventKind::Down(_) if e.row <= r.y + 1 => self.input(Esc),
                _ => {}
            }
            return;
        }
        if self.editing() {
            if matches!(e.kind, MouseEventKind::Down(_)) {
                self.input(if e.row == r.y { Esc } else { Enter });
                if self.action.is_none()
                    && self
                        .target
                        .as_deref()
                        .is_some_and(|id| M::direct(id).is_some())
                {
                    self.reset()
                }
            }
            return;
        }
        let header = if self.target.is_some() {
            Esc
        } else {
            match e.column.saturating_sub(r.x) {
                0..=4 => Char('r'),
                5..=9 if M::extra().is_some() => Char('+'),
                _ => Char('/'),
            }
        };
        if let Some(k) = self.list.click(e, r, header, Enter) {
            self.input(k)
        }
    }
}
