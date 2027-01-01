use super::*;
/// Fixed, percentage and weighted Fill tracks with a shared gap.
pub fn flex<const N: usize>(r: Rect, tracks: [Constraint; N], gap: u16) -> [Rect; N] {
    Layout::horizontal(tracks).spacing(gap).areas(r)
}
pub fn column<const N: usize>(r: Rect, tracks: [Constraint; N], gap: u16) -> [Rect; N] {
    Layout::vertical(tracks).spacing(gap).areas(r)
}
#[derive(Default)]
pub struct SplitPane {
    width: Option<u16>,
    grip: Rect,
    dragging: bool,
}
impl SplitPane {
    pub fn width(&self, r: Rect) -> u16 {
        self.width
            .unwrap_or((r.width / 3).clamp(23, 36))
            .clamp(16, r.width.saturating_sub(37).max(16))
            .min(r.width)
    }
    pub fn reset(&mut self) {
        self.grip = Rect::default();
        self.dragging = false
    }
    pub fn draw(&mut self, f: &mut Frame, r: Rect) -> (Rect, Rect) {
        let [a, g, b] = flex(
            r,
            [
                Constraint::Length(self.width(r)),
                Constraint::Length(1),
                Constraint::Fill(1),
            ],
            0,
        );
        self.grip = g;
        let on = hot(g, tr("ui.resize")) || self.dragging;
        f.render_widget(Block::new().bg(SURFACE), g);
        for y in 0..g.height {
            let mid = y == g.height / 2;
            f.render_widget(
                Paragraph::new(if mid { "⠿" } else { "│" }).fg(if on {
                    accent()
                } else if mid {
                    MUTED
                } else {
                    BAR
                }),
                row(g, y),
            )
        }
        (a, b)
    }
    pub fn mouse(&mut self, e: MouseEvent, r: Rect) -> bool {
        use MouseEventKind::*;
        let left = MouseButton::Left;
        match e.kind {
            Down(b) => self.dragging = b == left && self.grip.contains((e.column, e.row).into()),
            Drag(b) | Up(b) if b == left && self.dragging => {
                self.width = Some(e.column.saturating_sub(r.x));
                self.dragging = matches!(e.kind, Drag(_));
                return true;
            }
            Moved => self.dragging = false,
            _ => return false,
        }
        self.dragging
    }
}
