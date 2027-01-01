use super::*;
pub(super) fn profile() -> Vec<String> {
    use std::process::{Command, Stdio};
    let id = |flag: &str| {
        Command::new("/usr/bin/id")
            .arg(flag)
            .output()
            .ok()
            .filter(|v| v.status.success())
            .map(|v| crate::core::metrics::safe(&String::from_utf8_lossy(&v.stdout)))
            .unwrap_or_default()
    };
    let mut lines = vec![
        format!("{}   ·   UID {}", id("-un"), id("-u")),
        format!("{}  {}", tr("common.groups"), id("-Gn")),
    ];
    for (label, op) in [
        (tr("common.diagnostics"), Operation::Doctor),
        (tr("common.logs"), Operation::Logs),
        (tr("common.repair"), Operation::Repair),
        (tr("common.reboot"), Operation::Reboot),
    ] {
        let allowed = Command::new("/usr/bin/sudo")
            .args(["-n", "-l", crate::ADMIN, op.verb()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|v| v.success());
        lines.push(format!(
            "{label:<18}{}",
            if allowed {
                tr("common.allowed")
            } else {
                tr("common.unverified")
            }
        ))
    }
    lines
}
impl Desk {
    pub(super) fn hot(&self, r: Rect) -> bool {
        self.hover.is_some_and(|(x, y)| inside(r, x, y))
    }
    pub(super) fn button(&mut self, f: &mut Frame, r: Rect, label: &str, color: Color, c: Cmd) {
        let hot = self.hot(r);
        if hot {
            fill(f, r, HI)
        }
        center(f, r, label, if hot { Color::White } else { color });
        self.buttons.push((r, c));
    }
}
impl Desk {
    pub(super) fn taskbar(&mut self, f: &mut Frame, b: Rect, s: &Status) {
        fill(f, b, INK);
        let side = b.height > 1;
        let y = b.y;
        let x = b.x;
        let acc = apps::accent();
        let (_, m, d) = apps::date();
        let date = format!("{d:02}/{m:02}");
        let clock = apps::clock();
        let net = if s.interface.starts_with("wl") {
            match s.wifi_dbm {
                Some(-55..) => "▂▄▆ Wi-Fi",
                Some(-70..=-56) => "▂▄  Wi-Fi",
                Some(_) => "▂   Wi-Fi",
                None => "Wi-Fi",
            }
        } else {
            "↔ Ethernet"
        };
        let start = if side { b.width } else { 11 };
        self.button(
            f,
            Rect::new(x, y, start, 1),
            tr("common.profile"),
            acc,
            Cmd::Start,
        );
        let search = if side {
            b.width
        } else if b.width < 60 {
            8
        } else if b.width < 70 {
            12
        } else {
            20
        };
        let sr = if side {
            Rect::new(x, y + 1, search, 1)
        } else {
            Rect::new(x + start, y, search, 1)
        };
        fill(f, sr, FACE);
        self.button(
            f,
            sr,
            if search < 14 {
                tr("common.search")
            } else {
                tr("common.search_alt")
            },
            DIM,
            Cmd::Search,
        );
        let bottom = b.bottom() - 1;
        let right = b.right();
        let mut pos = if side { y + 2 } else { x + start + search };
        let mut end = if side { bottom - 3 } else { right - 25 };
        let unread = self.center.log.unread();
        let size = if side { 1 } else { 6 };
        end -= size;
        let bell = if side {
            Rect::new(x, end, b.width, 1)
        } else {
            Rect::new(end, y, size, 1)
        };
        let label = if side {
            format!("✉  {unread}  F11")
        } else {
            format!("✉ {unread}")
        };
        if unread > 0 {
            fill(f, bell, HI);
        }
        self.button(
            f,
            bell,
            &label,
            if unread > 0 { acc } else { DIM },
            Cmd::Notify(inbox::Action::Toggle),
        );
        if let Some(tag) = self.updates.available.clone() {
            let size = if side { 1 } else { (end - pos).min(11) };
            end -= size;
            let r = if side {
                Rect::new(x, end, b.width, 1)
            } else {
                Rect::new(end, y, size, 1)
            };
            let label = if r.width < 9 {
                "⇩".to_string()
            } else {
                format!("⇩ {tag}")
            };
            fill(f, r, FACE);
            self.button(f, r, &label, GREEN, Cmd::Open(10));
        }
        let buttons: Vec<_> = self
            .wins
            .iter()
            .map(|w| (w.kind, w.id, w.mini, w.view.busy()))
            .collect();
        let active = self.active().map(|i| self.wins[i].id);
        let tasks = buttons;
        let width = if side {
            b.width
        } else {
            ((end - pos) / tasks.len().max(1) as u16).clamp(3, 14)
        };
        for (k, id, mini, busy) in tasks {
            if pos + if side { 1 } else { width } > end {
                break;
            }
            let r = if side {
                Rect::new(x, pos, width, 1)
            } else {
                Rect::new(pos, y, width, 1)
            };
            let current = Some(id) == active;
            let sign = if busy {
                "◷"
            } else if id == 0 {
                APPS[k].sign
            } else if mini {
                "○"
            } else {
                "●"
            };
            let title = if k == 0 && id > 0 {
                let label = self
                    .wins
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.view.label())
                    .unwrap_or("Term");
                format!("{} {id}", if label == name(0) { "Term" } else { label })
            } else {
                name(k).into()
            };
            let label = if width > title.chars().count() as u16 + 2 {
                format!("{sign} {title}")
            } else if busy {
                format!("◷{}", APPS[k].sign)
            } else if k == 0 && id > 0 {
                format!(">{id}")
            } else {
                APPS[k].sign.into()
            };
            if current {
                fill(f, r, HI)
            }
            self.button(
                f,
                r,
                &label,
                if current { Color::White } else { APPS[k].color },
                if id == 0 { Cmd::Open(k) } else { Cmd::Task(id) },
            );
            pos += if side { 1 } else { width };
        }
        if side {
            for (dy, label, c) in [
                (3, net, Cmd::Open(3)),
                (2, &date, Cmd::Calendar),
                (1, &clock, Cmd::Calendar),
                (0, "⏻", Cmd::Power),
            ] {
                self.button(
                    f,
                    Rect::new(x, bottom - dy, b.width, 1),
                    label,
                    if dy == 0 { PINK } else { TEAL },
                    c,
                );
            }
        } else {
            self.button(f, Rect::new(right - 25, y, 10, 1), net, TEAL, Cmd::Open(3));
            self.button(
                f,
                Rect::new(right - 15, y, 12, 1),
                &format!("{date} {clock}"),
                TEXT,
                Cmd::Calendar,
            );
            self.button(f, Rect::new(right - 3, y, 3, 1), "⏻", PINK, Cmd::Power);
        }
    }
}
