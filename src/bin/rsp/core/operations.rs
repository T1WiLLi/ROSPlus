//! Shared RSP operations. Only explicitly listed helper verbs can become window actions.
use super::program::{CliApplication, Program};
use crate::admin;
use std::process::Command;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Doctor,
    Logs,
    Repair,
    Reboot,
    Poweroff,
    Notes,
    Download,
    Check,
    History,
    Apply,
    Trial,
    Confirm,
    Rollback,
}
use Operation::*;
pub const MAINTENANCE: &[Operation] = &[Doctor, Logs, Repair, Reboot, Poweroff];
pub const UPDATES: &[Operation] = &[
    Notes, Download, Check, History, Apply, Trial, Confirm, Rollback,
];
impl Operation {
    pub fn system(self) -> bool {
        UPDATES.contains(&self)
    }

    pub fn verb(self) -> &'static str {
        match self {
            Notes => "--github",
            Download => "--download",
            Check => "check",
            History => "history",
            Apply => "apply",
            Trial => "trial",
            Confirm => "confirm",
            Rollback => "rollback",
            Doctor => "doctor",
            Logs => "logs",
            Repair => "repair",
            Reboot => "reboot",
            Poweroff => "poweroff",
        }
    }
    pub fn needs_confirmation(self) -> bool {
        !matches!(self, Doctor | Logs | Notes | Check | History)
    }
    pub fn parse(args: &[&str]) -> Option<Self> {
        match args {
            ["update", "--check"] => Some(Check),
            ["update", "--history"] => Some(History),
            ["update"] => Some(Apply),
            ["update", "--boot"] => Some(Trial),
            ["confirm"] => Some(Confirm),
            ["rollback"] => Some(Rollback),
            ["doctor"] => Some(Doctor),
            ["logs"] => Some(Logs),
            ["repair"] => Some(Repair),
            ["reboot", "--confirm"] => Some(Reboot),
            ["poweroff", "--confirm"] => Some(Poweroff),
            _ => None,
        }
    }
}
impl Program for Operation {
    fn label(&self) -> &'static str {
        use super::preferences::tr;
        match self {
            Notes => tr("release.notes"),
            Download => tr("release.download"),
            Check => tr("updates.check"),
            History => tr("updates.history"),
            Apply => tr("updates.apply"),
            Trial => tr("updates.trial"),
            Confirm => tr("updates.confirm"),
            Rollback => tr("updates.rollback"),
            Doctor => tr("common.diagnostics"),
            Logs => tr("common.logs"),
            Repair => tr("common.restart_failed_services"),
            Reboot => tr("common.reboot_pi"),
            Poweroff => tr("common.power_off_pi"),
        }
    }
}
impl CliApplication for Operation {
    fn command(&self) -> Command {
        if matches!(self, Notes | Download) {
            let mut c = Command::new("/usr/local/bin/rsp");
            c.args(["update", self.verb()]);
            c
        } else if self.system() {
            crate::system(self.verb())
        } else {
            admin(self.verb())
        }
    }
}

pub fn manage(verb: &str, id: &str, value: &str) -> super::manager::ResultPage {
    use super::{manager::Page, metrics::safe, preferences::tr};
    use std::{io::Write, process::Stdio};
    if !std::path::Path::new("/usr/local/lib/rosplus/manage").is_file() {
        return Err(tr("mgr.migrate").into());
    }
    if id.is_empty()
        || id.len() > 200
        || id.starts_with('-')
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"@_.-".contains(&b))
        || value.contains(['\r', '\n'])
    {
        return Err(tr("mgr.error").into());
    }
    let mut child = admin("manage")
        .args([verb, id])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut pipe) = child.stdin.take() {
        let _ = writeln!(pipe, "{value}");
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "{} {}",
            tr("mgr.error"),
            safe(&String::from_utf8_lossy(&out.stderr))
        ));
    }
    if verb == "logs"
        || matches!(
            verb,
            "net-status" | "net-audit" | "net-profile" | "net-peer-add" | "net-admin-add"
        )
    {
        return Ok(Page::Report(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(safe)
                .collect(),
        ));
    }
    Ok(Page::Done)
}
