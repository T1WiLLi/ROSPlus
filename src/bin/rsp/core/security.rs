//! Shared allowlist for the terminal and the Security window.
use super::{
    manager::{Page, ResultPage},
    operations::manage,
    preferences::tr,
};
pub const READ: &[&str] = &["status", "audit", "profile"];
pub const COMMANDS: &[&str] = &[
    "status",
    "audit",
    "vpn-on",
    "vpn-off",
    "peer-add",
    "admin-add",
    "peer-remove",
    "profile",
    "dns-add",
    "dns-remove",
    "firewall-on",
    "firewall-off",
    "web-on",
    "web-off",
    "allow",
    "deny",
    "unallow",
    "undeny",
    "guard-on",
    "guard-off",
    "unblock",
    "private",
    "confirm",
    "cancel",
    "lan",
];
fn arity(op: &str) -> usize {
    match op {
        "peer-add" | "admin-add" => 2,
        "profile" | "vpn-on" | "peer-remove" | "dns-add" | "dns-remove" | "allow" | "deny"
        | "unallow" | "undeny" | "unblock" => 1,
        _ => 0,
    }
}
pub fn execute(op: &str, input: &str) -> ResultPage {
    if !COMMANDS.contains(&op)
        || input.chars().any(char::is_control)
        || input.len() > 350
        || input.split_whitespace().count() != arity(op)
    {
        return Err(tr("mgr.error").into());
    }
    manage(&format!("net-{op}"), "system", input)
}
pub fn cli(args: &[&str]) -> bool {
    let Some((&op, params)) = args.split_first() else {
        return cli(&["status"]);
    };
    if matches!(op, "--help" | "help") {
        for cmd in COMMANDS {
            let usage = match *cmd {
                "peer-add" | "admin-add" => "NAME PUBLIC_KEY",
                "vpn-on" => "ENDPOINT",
                "dns-add" | "dns-remove" => "HOSTNAME",
                "profile" | "peer-remove" => "NAME",
                "unblock" => "IP",
                "allow" | "deny" | "unallow" | "undeny" => "PORT/tcp|udp",
                "private" | "firewall-on" | "web-on" | "web-off" => "--confirm",
                _ => "",
            };
            println!("rsp security {cmd} {usage}")
        }
        return true;
    }
    let input = if matches!(op, "web-on" | "web-off") {
        if params != ["--confirm"] {
            eprintln!("{}  --confirm", tr("web.warning"));
            return false;
        }
        String::new()
    } else if matches!(op, "private" | "firewall-on") {
        if params != ["--confirm"] {
            eprintln!("{}  --confirm", tr("security.warning"));
            return false;
        }
        String::new()
    } else {
        params.join(" ")
    };
    match execute(op, &input) {
        Ok(Page::Report(lines)) => {
            for line in lines {
                println!("{line}")
            }
            true
        }
        Ok(_) => {
            println!("{}", tr("mgr.done"));
            true
        }
        Err(e) => {
            eprintln!("{e}");
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_unexpected_verbs_and_inputs() {
        for (cmd, input) in [
            ("boot", ""),
            ("scan", ""),
            ("expire", ""),
            ("peer-add", "one"),
            ("allow", "22/tcp\n"),
            ("private", "x"),
        ] {
            assert!(execute(cmd, input).is_err());
        }
        assert!(!cli(&["private"]));
        assert!(!cli(&["firewall-on"]));
    }
}
