//! A terminal border sits halfway across its cell. Leave its backdrop intact.
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Clear},
};

pub(crate) fn panel(f: &mut Frame, area: Rect, background: Color, border: Color, title: &str) {
    let body = area.inner(Margin::new(1, 1));
    f.render_widget(Clear, body);
    f.render_widget(
        Block::new().bg(background).fg(super::preferences::TEXT),
        body,
    );
    let mut frame = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(border).remove_modifier(Modifier::all()));
    if !title.is_empty() {
        frame = frame.title(format!(" {title} ").fg(border).bold())
    }
    f.render_widget(frame, area)
}
