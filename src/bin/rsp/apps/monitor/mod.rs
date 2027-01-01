use crate::core::list::size;
use crate::core::{list::ListState, metrics::Status, preferences::*, program::*};
use crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::prelude::*;
use ratatui::widgets::Paragraph;
pub struct Monitor {
    list: ListState,
    query: String,
    editing: bool,
    cpu: bool,
    history: Vec<(u64, f64, u64)>,
    cache: Option<(u64, bool, String)>,
    order: Vec<usize>,
    ids: Vec<(u32, u64)>,
    detail: Option<(u32, u64)>,
}
impl Default for Monitor {
    fn default() -> Self {
        Self {
            list: ListState::default(),
            query: String::new(),
            editing: false,
            cpu: true,
            history: vec![],
            ids: vec![],
            cache: None,
            order: vec![],
            detail: None,
        }
    }
}
impl Monitor {
    fn input(&mut self, k: KeyCode) {
        use KeyCode::*;
        if self.detail.is_some() {
            if matches!(k, Esc | Enter | Backspace) {
                self.detail = None
            }
            return;
        }
        if self.editing {
            match k {
                Enter => self.editing = false,
                Esc => {
                    self.editing = false;
                    self.query.clear()
                }
                Backspace => {
                    self.query.pop();
                }
                Char(c) if !c.is_control() && self.query.chars().count() < 48 => self.query.push(c),
                _ => {}
            }
            self.list.idx = 0;
            self.list.top = 0;
            return;
        }

        match k {
            Enter => self.detail = self.ids.get(self.list.idx).copied(),
            Esc => self.query.clear(),
            Char('/') => self.editing = true,
            Char('s') => {
                self.cpu = !self.cpu;
                self.list.idx = 0;
            }
            _ => self.list.navigate(k),
        }
    }
}
fn table(mut r: Rect) -> Rect {
    if r.height >= 10 {
        r.y += 4;
        r.height -= 4
    }
    r
}
impl Program for Monitor {
    fn label(&self) -> &'static str {
        tr("common.monitor")
    }
}
impl UiApplication for Monitor {
    fn dimensions(&self) -> (u16, u16) {
        if self.detail.is_some() {
            (54, 10)
        } else {
            (76, 24)
        }
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        self.input(k.code)
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        use KeyCode::*;
        if self.detail.is_some() {
            if matches!(e.kind, crossterm::event::MouseEventKind::Down(_)) {
                self.detail = None
            }
            return;
        }
        let r = table(r);
        let header = if e.column < r.x + 10 {
            Char('s')
        } else {
            Char('/')
        };
        if let Some(k) = self.list.click(e, r, header, Enter) {
            self.input(k)
        }
    }
    fn editing(&self) -> bool {
        self.editing
    }
    fn paste(&mut self, v: &str) {
        if self.editing {
            for c in v.chars().take(2048) {
                if !c.is_control() {
                    self.input(KeyCode::Char(c))
                }
            }
        }
    }

    fn draw(&mut self, f: &mut Frame, r: Rect, s: &Status) {
        if self.history.last().is_none_or(|v| v.0 != s.uptime) {
            self.history.push((s.uptime, s.cpu, s.ram_used));
            if self.history.len() > 90 {
                self.history.remove(0);
            }
        }
        if let Some((pid, start)) = self.detail {
            let content = if let Some(p) = s
                .processes
                .iter()
                .find(|p| p.pid == pid && p.started == start)
            {
                format!("  ‹ {}\n\n  {}   ·   PID {}   ·   {}\n  PPID {}    Threads {}\n  CPU {:.2}%    RSS {}\n  RAM {:.2}%",tr("common.back"),p.name,p.pid,p.state,p.parent,p.threads,p.cpu,size(p.rss),100.*p.rss as f64/s.ram_total.max(1) as f64)
            } else {
                format!(" ‹ {}  ·  PID {}  —", tr("common.back"), pid)
            };
            f.render_widget(Paragraph::new(content).fg(accent()), r);
            return;
        }
        let body = table(r);
        if body.y > r.y {
            let cores = s
                .cores
                .iter()
                .enumerate()
                .map(|(i, c)| format!(" {i}·{c:.0}%"))
                .collect::<Vec<_>>()
                .join(" ");
            let n = r.width.saturating_sub(21) as usize;
            let mut a = String::new();
            let mut b = String::new();
            let bar = |v: f64| {
                ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(v * 7.).round().clamp(0., 7.) as usize]
            };
            for (_, cpu, ram) in self
                .history
                .iter()
                .skip(self.history.len().saturating_sub(n))
            {
                a.push(bar(cpu / 100.));
                b.push(bar(*ram as f64 / s.ram_total.max(1) as f64));
            }
            let data = vec![
                Line::from(format!(" CPU {:>5.1}%        {a}", s.cpu)).fg(accent()),
                Line::from(format!(" RAM {:>10}    {b}", size(s.ram_used))).fg(MINT),
                Line::from(format!(" CPU{cores}   ·   {}", s.load)),
                Line::from(format!(
                    " / {} / {}   ·   {} ↓{} /s ↑{} /s",
                    size(s.disk_used),
                    size(s.disk_total),
                    s.interface,
                    size(s.rx_bps),
                    size(s.tx_bps)
                ))
                .fg(MUTED),
            ];
            f.render_widget(Paragraph::new(data), Rect::new(r.x, r.y, r.width, 4));
        }
        let r = body;
        let accent = accent();
        if !self
            .cache
            .as_ref()
            .is_some_and(|(t, c, q)| *t == s.uptime && *c == self.cpu && q == &self.query)
        {
            let query = self.query.to_lowercase();
            self.order.clear();
            self.order.extend(
                s.processes
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| {
                        query.is_empty()
                            || p.name.to_lowercase().contains(&query)
                            || p.pid.to_string().contains(&query)
                    })
                    .map(|(i, _)| i),
            );
            if self.cpu {
                self.order
                    .sort_by(|&a, &b| s.processes[b].cpu.total_cmp(&s.processes[a].cpu));
            }
            self.ids = self
                .order
                .iter()
                .map(|&i| {
                    let p = &s.processes[i];
                    (p.pid, p.started)
                })
                .collect();
            self.cache = Some((s.uptime, self.cpu, self.query.clone()));
        }
        let title = format!(
            " {} ↓ [s]  / {}{}",
            if self.cpu { "CPU" } else { "RAM" },
            if self.query.is_empty() && !self.editing {
                tr("common.filter")
            } else {
                &self.query
            },
            if self.editing { "▏" } else { "" }
        );
        let subtitle = format!(
            " {:>6} {:>6} {:>9}   {}",
            "PID",
            "CPU %",
            "RAM",
            format!(
                "{}{}",
                if r.width >= 64 { "          " } else { "" },
                tr("common.process")
            )
        );
        let lines = self.order.iter().map(|&i| {
            let Some(p) = s.processes.get(i) else {
                return Line::default();
            };
            let share = if self.cpu {
                p.cpu / 100.
            } else {
                p.rss as f64 / s.ram_total.max(1) as f64
            };
            let n = (share * 8.).ceil().clamp(0., 8.) as usize;
            let mut parts = vec![
                format!(" {:>6} ", p.pid).fg(MUTED),
                format!("{:>6.1} ", p.cpu).fg(MINT),
                format!("{:>9}   ", size(p.rss)).fg(accent),
            ];
            if r.width >= 64 {
                parts.push(
                    format!("{}{}  ", "━".repeat(n), "─".repeat(8 - n)).fg(if self.cpu {
                        MINT
                    } else {
                        accent
                    }),
                );
            }
            parts.push(p.name.as_str().into());
            Line::from(parts)
        });
        self.list.draw_rows(f, r, title, subtitle, lines);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    #[test]
    fn filter_isolates_shortcuts() {
        let mut app = Monitor::default();
        app.input(Char('/'));
        app.input(Char('s'));
        assert!(app.cpu && app.editing());
        assert_eq!(app.query, "s");
        app.input(Enter);
        app.input(Char('s'));
        assert!(!app.cpu && !app.editing());
    }
}
pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Monitor::default()))
}
