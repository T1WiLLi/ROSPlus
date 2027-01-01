use crate::core::{
    list::{size, ListState},
    metrics::Status,
    preferences::*,
    program::*,
};
use crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph, Sparkline},
};
#[derive(Default)]
pub struct Network {
    list: ListState,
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
        self.list.navigate(k.code)
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        if r.width < 46 || r.height < 10 {
            if let Some(k) = self.list.click(e, r, KeyCode::Null, KeyCode::Null) {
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
        if r.width < 46 || r.height < 10 {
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
        let [header, addr, body, foot] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Min(5),
            Constraint::Length(1),
        ])
        .areas(r);
        f.render_widget(
            Paragraph::new(format!("{title}   ·   {}", link.state))
                .fg(accent())
                .bg(BAR)
                .bold(),
            header,
        );
        f.render_widget(
            Paragraph::new(format!(" IPv4    {}\n MAC     {}", link.address, link.mac)).fg(TEXT),
            addr,
        );
        let [left, _, right] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(body);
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
            let mut data = vec![0; graph.width as usize];
            let count = values.len().min(data.len());
            data[graph.width as usize - count..].copy_from_slice(&values[values.len() - count..]);
            f.render_widget(
                Sparkline::default()
                    .data(&data)
                    .max(peak)
                    .style(Style::default().fg(color)),
                graph,
            );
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
