use crate::core::ui;
use crate::core::{
    list::{size, ListState},
    metrics::Status,
    preferences::*,
    program::*,
};
use crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph},
};
#[derive(Default)]
pub struct Network {
    list: ListState,
    tabs: ui::Controls<bool>,
    details: bool,
    last: Option<u64>,
    interface: String,
    rx: Vec<u64>,
    tx: Vec<u64>,
}
impl Program for Network {
    fn label(&self) -> &'static str {
        tr("common.network")
    }
}
impl UiApplication for Network {
    fn dimensions(&self) -> (u16, u16) {
        (62, 13)
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        if matches!(
            k.code,
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Right | KeyCode::Left
        ) {
            self.details = !self.details
        } else {
            self.list.navigate(k.code)
        }
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        if let Some(details) = self.tabs.click(e) {
            self.details = details;
            return;
        }
        if r.width < 46 || r.height < 10 || self.details {
            let skip = u16::from(r.width >= 46 && r.height >= 10);
            let table = Rect::new(r.x, r.y + skip, r.width, r.height - skip);
            if let Some(k) = self.list.click(e, table, KeyCode::Null, KeyCode::Null) {
                self.list.navigate(k)
            }
        }
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, s: &Status) {
        if self.interface != s.interface {
            self.rx.clear();
            self.tx.clear();
            self.interface.clone_from(&s.interface);
            self.last = None;
        }
        if self.last != Some(s.uptime) {
            self.last = Some(s.uptime);
            for (v, n) in [(&mut self.rx, s.rx_bps), (&mut self.tx, s.tx_bps)] {
                v.push(n);
                if v.len() > 96 {
                    v.remove(0);
                }
            }
        }
        let link = &s.link;
        let signal = s
            .wifi_dbm
            .map(|db| format!("{db} dBm"))
            .unwrap_or_else(|| "—".into());
        let title = format!(" ◉  {}  ·  {}", s.interface, s.hostname);
        self.tabs.clear();
        let wide = r.width >= 46 && r.height >= 10;
        if wide {
            self.tabs.tabs(
                f,
                ui::row(r, 0),
                &[(false, tr("ui.traffic")), (true, tr("ui.details"))],
                self.details as usize,
            )
        }
        if !wide || self.details {
            let r = if wide {
                Rect::new(r.x, r.y + 1, r.width, r.height - 1)
            } else {
                r
            };
            let mut lines = vec![];
            for (k, v) in [
                ("IPv4", link.address.clone()),
                ("MAC", link.mac.clone()),
                ("Signal", signal),
                (tr("common.state"), link.state.clone()),
                (tr("common.receive"), format!("{}/s", size(s.rx_bps))),
                (tr("common.send"), format!("{}/s", size(s.tx_bps))),
                ("↓ Total", size(s.rx_bytes)),
                ("↑ Total", size(s.tx_bytes)),
            ] {
                lines.push(Line::from(vec![format!(" {k:<12}").fg(MUTED), v.fg(MINT)]));
            }
            self.list
                .draw(f, r, title, tr("common.active_interface").into(), lines);
            return;
        }
        let [_, addr, body, foot] = ui::column(
            r,
            [
                Constraint::Length(1),
                Constraint::Length(2),
                Constraint::Min(5),
                Constraint::Length(1),
            ],
            0,
        );
        f.render_widget(
            Paragraph::new(format!(
                "{title}   ·   {}\n IPv4   {}     {}",
                link.state, link.address, link.mac
            ))
            .fg(TEXT),
            addr,
        );
        let [left, right] = ui::flex(body, [Constraint::Fill(1); 2], 1);
        let peak = self
            .rx
            .iter()
            .chain(&self.tx)
            .copied()
            .max()
            .unwrap_or(1)
            .max(1);
        for (rect, values, total, color, label) in [
            (left, &self.rx, s.rx_bytes, MINT, tr("common.receive")),
            (right, &self.tx, s.tx_bytes, accent(), tr("common.send")),
        ] {
            let [top, graph, bottom] = Layout::vertical([
                Constraint::Length(2),
                Constraint::Min(1),
                Constraint::Length(1),
            ])
            .areas(rect);
            f.render_widget(Block::new().bg(BAR), rect);
            f.render_widget(
                Paragraph::new(format!(
                    " {label}\n {}/s",
                    size(values.last().copied().unwrap_or(0))
                ))
                .fg(color)
                .bold(),
                top,
            );
            ui::chart(f, graph, values, peak, color);
            f.render_widget(
                Paragraph::new(format!(" Total  {}", size(total))).fg(TEXT),
                bottom,
            );
        }
        f.render_widget(
            Paragraph::new(format!(" Signal  {signal}   ·   2 s / ▏")).fg(MUTED),
            foot,
        );
    }
}
pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Network::default()))
}
