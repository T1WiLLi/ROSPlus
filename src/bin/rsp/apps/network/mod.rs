use crate::core::{list::size, metrics::safe};
use crate::core::{list::ListState, metrics::Status, preferences::*, program::*};
use crossterm::event::{KeyCode, KeyEvent, MouseEvent};
use ratatui::prelude::*;
use std::{ffi::CStr, fs, net::Ipv4Addr};
fn ipv4(name: &str) -> Option<Ipv4Addr> {
    // getifaddrs owns the linked list and its sockaddr values until freeifaddrs.
    unsafe {
        let mut head = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return None;
        }
        let mut p = head;
        let mut ip = None;
        while let Some(a) = p.as_ref() {
            if !a.ifa_addr.is_null()
                && (*a.ifa_addr).sa_family as i32 == libc::AF_INET
                && !a.ifa_name.is_null()
                && CStr::from_ptr(a.ifa_name).to_bytes() == name.as_bytes()
            {
                let addr = &*a.ifa_addr.cast::<libc::sockaddr_in>();
                ip = Some(Ipv4Addr::from(addr.sin_addr.s_addr.to_ne_bytes()));
                break;
            }
            p = a.ifa_next;
        }
        libc::freeifaddrs(head);
        ip
    }
}

#[derive(Default)]
pub struct Network {
    list: ListState,
}
impl Program for Network {
    fn label(&self) -> &'static str {
        tr("common.network")
    }
}
impl UiApplication for Network {
    fn dimensions(&self) -> (u16, u16) {
        (40, 13)
    }
    fn key(&mut self, k: KeyEvent, _: &Status) {
        self.list.navigate(k.code)
    }
    fn mouse(&mut self, e: MouseEvent, r: Rect, _: &Status) {
        if let Some(k) = self.list.click(e, r, KeyCode::Null, KeyCode::Null) {
            self.list.navigate(k)
        }
    }
    fn draw(&mut self, f: &mut Frame, r: Rect, s: &Status) {
        let mut lines: Vec<Line> = vec![];
        let title: String;
        let subtitle: String;
        title = format!(" ◉  {}  ·  {}", s.interface, s.hostname);
        subtitle = tr("common.active_interface").into();
        let net = |file: &str| {
            safe(
                &fs::read_to_string(format!("/sys/class/net/{}/{file}", s.interface))
                    .unwrap_or_default(),
            )
        };
        for (label, value) in [
            (
                "IPv4",
                ipv4(&s.interface)
                    .map(|ip| ip.to_string())
                    .unwrap_or_else(|| "—".into()),
            ),
            ("MAC", net("address")),
            (
                "Signal",
                s.wifi_dbm
                    .map(|db| format!("{db} dBm"))
                    .unwrap_or_else(|| "—".into()),
            ),
            (tr("common.state"), net("operstate")),
            (tr("common.receive"), format!("{}/s", size(s.rx_bps))),
            (tr("common.send"), format!("{}/s", size(s.tx_bps))),
            ("↓ Total", size(s.rx_bytes)),
            ("↑ Total", size(s.tx_bytes)),
        ] {
            lines.push(Line::from(vec![
                format!(" {label:<15}").fg(MUTED),
                value.fg(MINT),
            ]))
        }

        self.list.draw(f, r, title, subtitle, lines);
    }
}
pub fn launch() -> crate::plugins::Launch {
    Ok(Box::new(Network::default()))
}
