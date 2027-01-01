use super::*;
use std::process::Command;
fn active(service: &str) -> Option<bool> {
    match Command::new("/usr/bin/systemctl")
        .args(["is-active", "--quiet", service])
        .status()
        .ok()?
        .code()?
    {
        0 => Some(true),
        3 => Some(false),
        _ => None,
    }
}
pub(super) fn load() -> ResultPage {
    let data = match security::execute("status", "") {
        Ok(Page::Report(lines)) => lines,
        _ => vec![],
    };
    let timer = if data.iter().any(|s| s == "SSH guard   ON") {
        active("rsp-ssh-scan.timer")
    } else {
        None
    };
    let dns = if data.iter().any(|s| s.starts_with("WireGuard   10.77.")) {
        active("rsp-dns")
    } else {
        None
    };
    Ok(Page::Cards(cards(&data, timer, dns)))
}
fn cards(lines: &[String], timer: Option<bool>, dns: Option<bool>) -> Vec<Card> {
    let has = |v: &str| lines.iter().any(|s| s == v);
    let trial = lines.iter().any(|s| s.starts_with("Trial   "));
    let flag = |yes: bool, no: bool| match (yes, no) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    };
    let vpn = flag(
        lines.iter().any(|s| s.starts_with("WireGuard   10.77.")),
        has("WireGuard   OFF"),
    );
    let dns = match vpn {
        Some(true) => dns,
        other => other,
    };
    let configured = flag(has("SSH guard   ON"), has("SSH guard   OFF"));
    let guard = match configured {
        Some(true) if timer != Some(true) => None,
        other => other,
    };
    let private = flag(has("SSH   VPN only"), has("SSH   LAN"));
    let ufw = flag(has("Status: active"), has("Status: inactive"));
    let managed = has("UFW   managed");
    let web = lines.iter().any(|line| {
        line.contains("80,443/tcp") && line.contains("ALLOW") && line.ends_with("# ROSPlus-Web")
    });
    let peers = lines
        .iter()
        .filter(|s| matches!(s.split_whitespace().nth(1), Some("admin" | "app")))
        .count();
    let blocked = lines
        .iter()
        .skip_while(|s| !s.contains("elements ="))
        .take_while(|s| !s.starts_with("Status:"))
        .flat_map(|line| line.split_whitespace())
        .filter(|s| s.trim_matches(',').parse::<std::net::Ipv4Addr>().is_ok())
        .count();
    let rules = lines
        .iter()
        .filter(|s| s.trim_start().starts_with('['))
        .count();
    let mut out = vec![];
    for (id, icon, state, detail) in [
        ("status", "◈", None, tr("shield.report").into()),
        (
            "vpn",
            "◇",
            vpn,
            format!("{}  ·  {peers}    10.77.0.1", tr("shield.peers")),
        ),
        ("dns", "◎", dns, tr("shield.dnsInfo").into()),
        (
            "ufw",
            "▤",
            ufw,
            match ufw {
                Some(false) => format!("{}\n{}", tr("web.defaults"), tr("web.private")),
                Some(true) => format!(
                    "{} · {rules}\n{}",
                    tr("shield.rules"),
                    tr(if web { "web.present" } else { "web.absent" })
                ),
                None => tr("shield.refresh").into(),
            },
        ),
        ("ssh", "⌂", private, tr("shield.sshInfo").into()),
        (
            "guard",
            "◆",
            guard,
            if configured == Some(true) && guard.is_none() {
                tr("shield.timer").into()
            } else if guard == Some(true) {
                format!(
                    "{}\n{}  ·  {blocked}",
                    tr("shield.block"),
                    tr("shield.blocked")
                )
            } else {
                tr("shield.block").into()
            },
        ),
        ("audit", "≡", None, tr("shield.events").into()),
    ] {
        let title = tr(match id {
            "status" => "shield.overview",
            "vpn" => "shield.vpn",
            "dns" => "shield.dns",
            "ufw" => "shield.ufw",
            "ssh" => "shield.ssh",
            "guard" => "shield.guard",
            _ => "shield.audit",
        });
        let mut badge = match (id, state) {
            ("status", _) if trial => tr("shield.trial").to_string(),
            ("status", _) if !lines.is_empty() => format!(
                "{}   {} / 3",
                tr("shield.enabled"),
                [vpn, ufw, guard]
                    .into_iter()
                    .filter(|&v| v == Some(true))
                    .count()
            ),
            ("audit", _) => String::new(),
            ("ssh", Some(true)) => tr("shield.vpnOnly").into(),
            ("ssh", Some(false)) => tr("shield.local").into(),
            (_, Some(true)) => format!("●  {}", tr("shield.on")),
            (_, Some(false)) => format!("○  {}", tr("shield.off")),
            (_, None) => format!("?  {}", tr("shield.unknown")),
        };
        if trial && matches!(id, "ssh" | "ufw") {
            badge.push_str(&format!("  ·  {}", tr("shield.trial")));
        }
        let color = match state {
            Some(true) => MINT,
            Some(false) => MUTED,
            None => accent(),
        };
        let mut card = Card::new(
            id,
            icon,
            title,
            &badge,
            if lines.is_empty() && id != "audit" {
                tr("shield.refresh")
            } else {
                &detail
            },
            color,
        );
        match (id, state) {
            ("guard", Some(true)) => card.hidden.push("guard-on"),
            ("guard", Some(false)) => card.hidden.extend(["guard-off", "unblock"]),
            ("ssh", _) | ("ufw", _) if !trial && !lines.is_empty() => {
                card.hidden.extend(["confirm", "cancel"])
            }
            _ => {}
        }
        if let Some(on) = state {
            match id {
                "guard" => card
                    .switches
                    .push((if on { "guard-off" } else { "guard-on" }, on)),
                "ufw" => card
                    .switches
                    .push((if on { "firewall-off" } else { "firewall-on" }, on)),
                _ => {}
            }
        }
        if id == "ufw" {
            if ufw != Some(false) || trial || managed {
                card.hidden.push("firewall-on");
            }
            if ufw != Some(true) || !managed || trial {
                card.hidden.extend([
                    "web-on",
                    "web-off",
                    "allow",
                    "deny",
                    "unallow",
                    "undeny",
                    "firewall-off",
                ]);
            } else {
                card.switches
                    .push((if web { "web-off" } else { "web-on" }, web));
                card.hidden.push(if web { "web-on" } else { "web-off" });
            }
        }
        out.push(card);
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_web_requires_confirmed_management_and_ignores_private_https() {
        let mut lines = vec![
            "Status: active".to_string(),
            "[ 1] 10.77.0.1 443/tcp on rsp0 ALLOW IN Anywhere".into(),
        ];
        assert!(cards(&lines, None, None)[3].hidden.contains(&"web-on"));
        lines.push("UFW   managed".into());
        assert!(!cards(&lines, None, None)[3].hidden.contains(&"web-on"));
        lines.push("[ 2] 80,443/tcp ALLOW IN Anywhere # ROSPlus-Web".into());
        let web = cards(&lines, None, None);
        assert!(web[3].hidden.contains(&"web-on"));
        assert!(!web[3].hidden.contains(&"web-off"));
        lines.push("Trial   firewall   5 min".into());
        assert!(cards(&lines, None, None)[3].hidden.contains(&"web-off"));
    }
    #[test]
    fn distinguishes_active_disabled_and_unknown() {
        let lines = vec![
            "SSH guard   ON".into(),
            "elements = { 10.1.2.3 timeout 15m }".into(),
            "Status: active".into(),
        ];
        let live = cards(&lines, Some(true), None);
        assert!(live[5].hidden.contains(&"guard-on"));
        assert_eq!(live[5].switches, vec![("guard-off", true)]);
        assert!(cards(&lines, Some(false), None)[5].switches.is_empty());
        assert!(live[5].detail.contains("·  1"));
        assert!(cards(&lines, Some(false), None)[5]
            .badge
            .contains(tr("shield.unknown")));
        assert!(cards(&[], None, None)[5]
            .badge
            .contains(tr("shield.unknown")));
        assert!(cards(&["SSH guard   OFF".into()], None, None)[5]
            .hidden
            .contains(&"guard-off"));
    }
}
