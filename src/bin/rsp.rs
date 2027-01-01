use crate::core::preferences::tr;
#[path = "rsp/core/mod.rs"]
mod core;
#[path = "rsp/desktop/mod.rs"]
mod desktop;
#[path = "rsp/plugins/mod.rs"]
mod plugins;
#[path = "rsp/projects/mod.rs"]
mod projects;
#[path = "rsp/releases.rs"]
mod releases;
use crate::core::{metrics::Meter, operations::Operation, program::CliApplication};
use std::{
    env,
    io::{self, IsTerminal},
    os::unix::process::CommandExt,
    process::{Command, ExitCode},
};
const ADMIN: &str = "/usr/local/lib/rosplus/admin";
fn admin(action: &str) -> Command {
    let mut c = Command::new("/usr/bin/sudo");
    c.args(["-n", ADMIN, action]);
    c
}
fn system(verb: &str) -> Command {
    let mut c = Command::new("/usr/bin/sudo");
    c.args(["-n", "/usr/local/lib/rosplus/system", verb]);
    c
}
fn allowed(a: &[&str]) -> bool {
    if let ["rsp", "security", op, ..] = a {
        return core::security::COMMANDS.contains(op);
    }
    matches!(a,["rsp",args @ ..] if Operation::parse(args).is_some())
        || matches!(
            a,
            [] | ["rsp"]
                | ["rsp", "update", "--stage"]
                | ["rsp", "status"]
                | ["rsp", "status", "--json"]
                | [
                    "rsp",
                    "update" | "rollback" | "confirm" | "help" | "--help" | "-h" | "--version"
                ]
        )
}
fn inside_desktop() -> bool {
    if env::var_os("ROSPLUS_TERMINAL").is_some() {
        return true;
    }
    // Shells already running before 0.3.2 have no marker. Check only ancestors
    // of this process so separate SSH logins can still open their own desktops.
    let mut pid = std::process::id();
    for _ in 0..32 {
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            break;
        };
        let Some((_, fields)) = stat.rsplit_once(") ") else {
            break;
        };
        let Some(parent) = fields
            .split_whitespace()
            .nth(1)
            .and_then(|p| p.parse::<u32>().ok())
        else {
            break;
        };
        if parent <= 1 {
            break;
        }
        pid = parent;
        if std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|s| s.trim() == "rsp") {
            return true;
        }
    }
    false
}
fn dispatch() -> io::Result<bool> {
    let argv: Vec<_> = env::args().collect();
    let mut a: Vec<_> = argv.iter().skip(1).map(String::as_str).collect();
    if argv[0].ends_with("rsp-login") {
        let words: Vec<&str> = match a.as_slice() {
            [] => vec![],
            ["-c", cmd] => cmd.split_ascii_whitespace().collect(),
            _ => return Ok(false),
        };
        if !allowed(&words) {
            eprintln!("{}", tr("error.unknown"));
            return Ok(false);
        }
        let args = words.get(1..).unwrap_or_default();
        // The stable login binary can always recover a broken dashboard.
        if args == ["update", "--stage"] {
            return Err(system("stage").exec());
        }
        if let Some(op) = Operation::parse(args).filter(|op| op.system()) {
            return Err(op.command().exec());
        }
        return Err(Command::new("/usr/local/bin/rsp").args(args).exec());
    }
    if let ["-c", cmd] = a.as_slice() {
        let words: Vec<_> = cmd.split_ascii_whitespace().collect();
        if !allowed(&words) {
            return Ok(false);
        }
        a = words.into_iter().skip(1).collect();
    }
    if let Some(op) = Operation::parse(&a) {
        return Err(op.command().exec());
    }
    match a.as_slice() {
        ["--project-refresh", id] => return Ok(projects::refresh(id)),
        ["--project-console", id] => {
            return Ok(projects::delivery::shell(&id.replace('.', "/")).is_ok())
        }
        ["--project-helper"] => return Ok(projects::helper()),
        ["app", args @ ..] => {
            return match projects::cli(args) {
                Ok(()) => Ok(true),
                Err(e) => {
                    eprintln!("ROSPlus • {e}");
                    Ok(false)
                }
            }
        }
        ["security", args @ ..] => return Ok(core::security::cli(args)),
        [] if inside_desktop() => println!("{}", tr("cli.already")),
        ["update", arg @ ("--github" | "--download")] => {
            match releases::query(*arg == "--download") {
                Ok(lines) => {
                    for line in lines {
                        println!("{line}")
                    }
                }
                Err(msg) => {
                    eprintln!("{msg}");
                    return Ok(false);
                }
            }
        }
        ["watch"] => core::alerts::watch()?,
        [] if io::stdin().is_terminal() && io::stdout().is_terminal() => {
            let _ = core::alerts::start();
            desktop::run()?
        }
        ["--version"] => println!("ROSPlus {}", env!("CARGO_PKG_VERSION")),
        [] | ["status"] | ["status", "--json"] => {
            let mut meter = Meter::default();
            meter.sample();
            std::thread::sleep(std::time::Duration::from_millis(300));
            let s = meter.sample();
            if a.len() == 2 {
                println!("{}", serde_json::to_string(&s)?)
            } else {
                println!("ROSPlus {}  ·  {}  ·  {}", s.version, s.hostname, s.kernel);
                println!(
                    "CPU {:.1}%   {}°C   RAM {:.1} {} / {:.1} MB",
                    s.cpu,
                    s.temp
                        .map(|v| format!("{v:.1}"))
                        .unwrap_or_else(|| "—".into()),
                    s.ram_used as f64 / 1e6,
                    tr("cli.memory"),
                    s.ram_total as f64 / 1e6
                );
                println!(
                    "SD {:.2} {}   {} ↓ {} B/s ↑ {} B/s",
                    s.disk_available as f64 / 1e9,
                    tr("cli.disk"),
                    s.interface,
                    s.rx_bps,
                    s.tx_bps
                );
            }
        }
        ["update", "--stage"] => return Err(system("stage").exec()),
        ["help" | "--help" | "-h"] => {
            println!(
                "ROSPlus {} · rsp [{}]",
                env!("CARGO_PKG_VERSION"),
                tr("cli.usage")
            );
            for (cmd, key) in [
                ("status [--json]", "cli.status"),
                ("watch", "app.alerts"),
                ("security --help", "app.security"),
                ("app --help", "app.projects"),
                ("doctor", "cli.doctor"),
                ("logs", "cli.logs"),
                ("repair", "common.restart_failed_services"),
                ("update --github", "release.notes"),
                ("update --download", "release.download"),
                ("update --stage", "updates.stage"),
                ("update --check", "updates.check"),
                ("update --history", "updates.history"),
                ("update", "updates.apply"),
                ("update --boot", "updates.trial"),
                ("confirm", "updates.confirm"),
                ("rollback", "cli.rollback"),
                ("reboot --confirm", "common.reboot_pi"),
                ("poweroff --confirm", "common.power_off_pi"),
                ("--version", "cli.version"),
                ("help, -h, --help", "cli.help"),
            ] {
                println!("  {cmd:<20} {}", tr(key));
            }
            println!("{}", tr("cli.tip"));
        }
        _ => {
            eprintln!("{}", tr("error.unknown"));
            return Ok(false);
        }
    }
    Ok(true)
}
fn main() -> ExitCode {
    match dispatch() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("ROSPlus • {e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ssh_commands() {
        assert!(allowed(&["rsp", "status", "--json"]));
        assert!(allowed(&["rsp", "update", "--stage"]));
        assert!(allowed(&["rsp", "update", "--history"]));
        assert!(!allowed(&["rsp", "update", "--stage", "foo"]));
        for alias in ["--help", "-h", "help"] {
            assert!(allowed(&["rsp", alias]));
        }
        for a in [
            vec!["bash"],
            vec!["rsp", "status", ";id"],
            vec!["rsp", "reboot"],
            vec!["rsp", "shell"],
            vec!["internal-sftp"],
        ] {
            assert!(!allowed(&a));
        }
    }
}
