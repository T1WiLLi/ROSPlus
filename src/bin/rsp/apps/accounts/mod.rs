//! Local identities. Only the privileged helper grants access.
use crate::core::{manager::*, metrics::safe, operations::manage, preferences::*};
use std::{fs, path::Path};
struct Accounts;
pub fn launch() -> crate::plugins::Launch {
    crate::core::manager::launch::<Accounts>()
}
const DIR: &str = "/etc/rosplus/agents";
fn marker(id: &str, suffix: &str) -> bool {
    !id.contains('/') && Path::new(DIR).join(format!("{id}{suffix}")).is_file()
}
fn managed(id: &str) -> bool {
    marker(id, ".uid")
}
fn role(id: &str) -> &'static str {
    if !managed(id) {
        "acct.protected"
    } else if id.starts_with("rsp-") {
        "acct.agent"
    } else if marker(id, ".observer") {
        "acct.observer"
    } else {
        "acct.member"
    }
}
fn access(id: &str) -> &'static str {
    if !managed(id) {
        return "acct.external";
    }
    match fs::read_to_string(format!("{DIR}/{id}.mode"))
        .unwrap_or_default()
        .trim()
    {
        "key-only" => "acct.public",
        "password-only" => "acct.pass",
        "either" => "acct.both",
        _ if id.starts_with("rsp-") && marker(id, "") => "acct.public",
        _ => "acct.off",
    }
}
fn owner() -> bool {
    let Ok(conf) = fs::read_to_string("/etc/ssh/sshd_config.d/00-rsos.conf") else {
        return false;
    };
    let Some((user, _)) = conf
        .lines()
        .find_map(|l| l.strip_prefix("AllowUsers "))
        .and_then(|s| s.split_once('@'))
    else {
        return false;
    };
    let uid = unsafe { libc::getuid() };
    fs::read_to_string("/etc/passwd")
        .unwrap_or_default()
        .lines()
        .any(|line| {
            let mut p = line.split(':');
            p.next() == Some(user) && p.nth(1).and_then(|v| v.parse().ok()) == Some(uid)
        })
}
fn rows() -> ResultPage {
    let mut items = vec![];
    if owner() {
        items.push(Card::new(
            "+member",
            "+",
            tr("acct.add"),
            tr("acct.member"),
            tr("acct.login"),
            accent(),
        ));
        items.push(Card::new(
            "+agent",
            "+",
            tr("acct.create"),
            tr("acct.agent"),
            tr("acct.name"),
            accent(),
        ));
    }
    let users = fs::read_to_string("/etc/passwd").map_err(|e| e.to_string())?;
    for line in users.lines() {
        let mut parts = line.split(':');
        let Some(id) = parts.next() else { continue };
        let Some(uid) = parts.nth(1).and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        if uid != 0 && !(1000..60000).contains(&uid) {
            continue;
        }
        let mode = access(id);
        let color = match mode {
            "acct.external" => MUTED,
            "acct.off" => TEXT,
            _ => MINT,
        };
        let key = tr(if marker(id, "") {
            "panel.yes"
        } else {
            "panel.no"
        });
        let mut card = Card::new(
            id,
            if id.starts_with("rsp-") { "⚙" } else { "◉" },
            &safe(id),
            tr(role(id)),
            &format!(
                "SSH   {}\n{}   {key}    ·    UID {uid}",
                tr(mode),
                tr("panel.key")
            ),
            color,
        );
        card.commands = Some(Accounts::actions(id));
        items.push(card);
    }
    Ok(Page::Cards(items))
}
impl Model for Accounts {
    const TITLE: &'static str = "app.accounts";
    const HEADER: &'static str = "acct.header";
    fn direct(id: &str) -> Option<Action> {
        match id {
            "+member" => Some(Action("member-create", "acct.add")),
            "+agent" => Some(Action("create", "acct.create")),
            _ => None,
        }
    }
    fn field(verb: &str) -> Option<&'static str> {
        match verb {
            "member-create" => Some("acct.login"),
            "create" => Some("acct.name"),
            "key" => Some("acct.key"),
            "password" => Some("acct.secret"),
            _ => None,
        }
    }
    fn min_rows() -> usize {
        10
    }
    fn stay(verb: &str) -> bool {
        matches!(
            verb,
            "member"
                | "observer"
                | "password"
                | "key"
                | "key-only"
                | "password-only"
                | "either"
                | "revoke"
        )
    }
    fn secret(verb: &str) -> bool {
        verb == "password"
    }
    fn subtitle(id: &str) -> String {
        format!(
            " {}  ·  {}  ·  {}",
            tr(role(id)),
            tr(access(id)),
            tr("common.back")
        )
    }
    fn actions(id: &str) -> Vec<Action> {
        let mut a = vec![Action("info", "mgr.info")];
        if !managed(id) || !owner() {
            return a;
        }
        if id.starts_with("rsp-") {
            a.push(Action("key", "acct.activate"));
        } else {
            a.extend([
                Action("key", "acct.replace"),
                Action("password", "acct.password"),
                Action("key-only", "acct.k"),
                Action("password-only", "acct.p"),
                Action("either", "acct.either"),
            ]);
            a.push(if marker(id, ".observer") {
                Action("member", "acct.demote")
            } else {
                Action("observer", "acct.promote")
            });
        }
        a.push(Action("revoke", "acct.revoke"));
        a.push(Action(
            "delete",
            if id.starts_with("rsp-") {
                "acct.delete_agent"
            } else {
                "acct.delete"
            },
        ));
        a
    }
    fn run(id: &str, verb: &str, value: &str) -> ResultPage {
        match verb {
            "list" => rows(),
            "info" => {
                let out = std::process::Command::new("/usr/bin/id")
                    .args(["--", id])
                    .output()
                    .map_err(|e| e.to_string())?;
                let desc = match role(id) {
                    "acct.agent" => "acct.scope",
                    "acct.member" => "acct.basic",
                    "acct.observer" => "acct.read",
                    _ => "acct.locked",
                };
                Ok(Page::Report(vec![
                    safe(&String::from_utf8_lossy(&out.stdout)),
                    tr(desc).into(),
                    tr("acct.help").into(),
                ]))
            }
            "create" | "member-create" => manage(verb, value, ""),
            _ => manage(verb, id, value),
        }
    }
}
