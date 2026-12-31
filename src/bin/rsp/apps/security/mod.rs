//! Security settings reuse the same operations as rsp security.
use crate::core::{manager::*, preferences::*, security};
struct Security;
pub fn launch() -> crate::plugins::Launch {
    crate::core::manager::launch::<Security>()
}
const SECTIONS: &[(&str, &str)] = &[
    ("status", "security.status"),
    ("vpn", "security.section.vpn"),
    ("dns", "security.section.dns"),
    ("ufw", "security.section.ufw"),
    ("ssh", "security.section.ssh"),
    ("guard", "security.section.guard"),
    ("audit", "security.audit"),
];
impl Model for Security {
    const TITLE: &'static str = "app.security";
    const HEADER: &'static str = "security.header";
    fn min_rows() -> usize {
        9
    }
    fn subtitle(_: &str) -> String {
        tr("security.hint").into()
    }
    fn direct(id: &str) -> Option<Action> {
        match id {
            "status" => Some(Action("status", "security.status")),
            "audit" => Some(Action("audit", "security.audit")),
            _ => None,
        }
    }
    fn actions(id: &str) -> Vec<Action> {
        match id {
            "vpn" => vec![
                Action("vpn-on", "security.vpn-on"),
                Action("peer-add", "security.peer-add"),
                Action("admin-add", "security.admin-add"),
                Action("profile", "security.profile"),
                Action("peer-remove", "security.peer-remove"),
                Action("vpn-off", "security.vpn-off"),
            ],
            "dns" => vec![
                Action("dns-add", "security.dns-add"),
                Action("dns-remove", "security.dns-remove"),
            ],
            "ufw" => vec![
                Action("firewall-on", "security.firewall-on"),
                Action("confirm", "security.confirm"),
                Action("cancel", "security.cancel"),
                Action("allow", "security.allow"),
                Action("deny", "security.deny"),
                Action("unallow", "security.unallow"),
                Action("undeny", "security.undeny"),
                Action("firewall-off", "security.firewall-off"),
            ],
            "ssh" => vec![
                Action("private", "security.private"),
                Action("confirm", "security.confirm"),
                Action("cancel", "security.cancel"),
                Action("lan", "security.lan"),
            ],
            "guard" => vec![
                Action("guard-on", "security.guard-on"),
                Action("unblock", "security.unblock"),
                Action("guard-off", "security.guard-off"),
            ],
            _ => vec![],
        }
    }
    fn field(op: &str) -> Option<&'static str> {
        match op {
            "peer-add" | "admin-add" => Some("security.client"),
            "vpn-on" => Some("security.endpoint"),
            "profile" | "peer-remove" => Some("security.name"),
            "dns-add" | "dns-remove" => Some("security.domain"),
            "allow" | "deny" | "unallow" | "undeny" => Some("security.port"),
            "unblock" => Some("security.ip"),
            _ => None,
        }
    }
    fn mutable(op: &str) -> bool {
        !security::READ.contains(&op) || Self::field(op).is_some()
    }
    fn run(_: &str, op: &str, input: &str) -> ResultPage {
        if op == "list" {
            return Ok(Page::Rows(
                SECTIONS
                    .iter()
                    .map(|&(id, key)| {
                        Item(
                            id.into(),
                            format!("  ›  {}", tr(key)),
                            match id {
                                "status" => MINT,
                                "audit" => MUTED,
                                _ => TEXT,
                            },
                        )
                    })
                    .collect(),
            ));
        }
        security::execute(op, input)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_security_action_is_reachable() {
        for cmd in security::COMMANDS {
            assert!(
                SECTIONS
                    .iter()
                    .any(|(id, _)| Security::direct(id).is_some_and(|a| a.0 == *cmd)
                        || Security::actions(id).iter().any(|a| a.0 == *cmd)),
                "{cmd}"
            );
        }
    }
    #[test]
    fn desktop_and_mouse_render_in_compact_windows() {
        use crate::core::metrics::Status;
        use crossterm::event::*;
        use ratatui::{backend::TestBackend, Terminal};
        let mut view = launch().ok().unwrap();
        for _ in 0..500 {
            view.poll();
            if !view.pending() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2))
        }
        assert!(!view.pending());
        let status = Status::default();
        for (w, h) in [(74, 14), (28, 7)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| view.draw(f, f.area(), &status)).unwrap();
            view.mouse(
                MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: 3,
                    row: 3,
                    modifiers: KeyModifiers::NONE,
                },
                ratatui::layout::Rect::new(0, 0, w, h),
                &status,
            );
            view.key(KeyEvent::from(KeyCode::Enter), &status);
            assert!(view.editing());
            view.key(KeyEvent::from(KeyCode::Esc), &status);
            assert!(!view.editing() && !view.pending());
            view.key(KeyEvent::from(KeyCode::Esc), &status);
        }
    }
}
