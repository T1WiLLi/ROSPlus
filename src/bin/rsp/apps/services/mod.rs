use crate::core::{manager::*, metrics::safe, operations::manage, preferences::*};
use std::{collections::BTreeMap, process::Command};
struct Services;
pub fn launch() -> crate::plugins::Launch {
    super::super::core::manager::launch::<Services>()
}
fn system(args: &[&str]) -> Result<String, String> {
    let out = Command::new("/usr/bin/systemctl")
        .args(["--plain", "--no-pager", "--no-legend", "--full"])
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(safe(&String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
fn rows(files: &str, units: &str) -> Vec<Item> {
    let mut map = BTreeMap::new();
    for line in files.lines() {
        let mut it = line.split_whitespace();
        if let Some(name) = it.next() {
            map.insert(name, ("—", it.next().unwrap_or("—")));
        }
    }
    for line in units.lines() {
        let mut it = line.split_whitespace();
        if let Some(name) = it.next() {
            let state = it.nth(1).unwrap_or("—");
            map.entry(name).or_insert(("—", "—")).0 = state;
        }
    }
    let mut v: Vec<_> = map
        .into_iter()
        .map(|(name, (state, boot))| {
            let color = match state {
                "active" => MINT,
                "failed" => PINK,
                _ => TEXT,
            };
            Item(
                name.into(),
                format!(" {:<10} {:<15} {}", state, boot, safe(name)),
                color,
            )
        })
        .collect();
    v.sort_by_key(|i| {
        if i.2 == PINK {
            0
        } else if i.2 == MINT {
            1
        } else {
            2
        }
    });
    v
}
impl Model for Services {
    const TITLE: &'static str = "app.services";
    const HEADER: &'static str = "svc.header";
    fn card(Item(id, line, tone): Item) -> Card {
        let mut fields = line.split_whitespace();
        let state = fields.next().unwrap_or("—");
        let boot = fields.next().unwrap_or("—");
        let mut card = Card::new(
            &id,
            match state {
                "active" => "●",
                "failed" => "!",
                "inactive" => "○",
                _ => "·",
            },
            id.trim_end_matches(".service"),
            state,
            &format!("{}  ·  {boot}\n{id}", tr("panel.boot")),
            tone,
        );
        if matches!(state, "active" | "inactive" | "failed") {
            let active = state == "active";
            card.hidden.push(if active { "start" } else { "stop" });
            card.switches
                .push((if active { "stop" } else { "start" }, active));
        }
        if matches!(boot, "enabled" | "disabled") {
            let enabled = boot == "enabled";
            card.hidden.push(if enabled { "enable" } else { "disable" });
            card.switches
                .push((if enabled { "disable" } else { "enable" }, enabled))
        }
        card
    }
    fn actions(id: &str) -> Vec<Action> {
        let mut a = vec![Action("info", "mgr.info"), Action("logs", "common.logs")];
        if matches!(
            id,
            "cron.service" | "bluetooth.service" | "systemd-timesyncd.service"
        ) || id.starts_with("rsp-app-")
        {
            a.extend([
                Action("start", "svc.start"),
                Action("stop", "svc.stop"),
                Action("restart", "svc.restart"),
                Action("enable", "svc.enable"),
                Action("disable", "svc.disable"),
            ]);
        }
        if matches!(
            id,
            "systemd-timesyncd.service"
                | "systemd-resolved.service"
                | "rsos-wifi.service"
                | "ssh.service"
        ) {
            a.push(Action("repair", "common.restart_failed_services"));
        }
        a
    }
    fn run(id: &str, verb: &str, _: &str) -> ResultPage {
        use crate::core::{alerts::installed, operations::Operation, program::CliApplication};
        const PROPS:&str=concat!("--property=Id,Description,LoadState,ActiveState,SubState,UnitFileState,",
        "MainPID,MemoryCurrent,CPUUsageNSec,TasksCurrent,ActiveEnterTimestamp,NRestarts,Result,FragmentPath");
        match verb {
            "list" => {
                let files = system(&["list-unit-files", "--type=service"])?;
                let units = system(&["list-units", "--all", "--type=service"])?;
                Ok(Page::Rows(rows(&files, &units)))
            }
            "info" => {
                let data = system(&["show", PROPS, "--", id])?;
                Ok(Page::Report(data.lines().map(safe).collect()))
            }
            "repair" => Operation::Repair.output().map(Page::Report),
            "logs" if !installed() => {
                let mut lines = vec![tr("svc.partial").to_string()];
                let short = id.trim_end_matches(".service");
                lines.extend(
                    Operation::Logs
                        .output()?
                        .into_iter()
                        .filter(|l| l.contains(short)),
                );
                Ok(Page::Report(lines))
            }
            _ => manage(verb, id, ""),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protects_access() {
        assert_eq!(Services::actions("ssh.service").len(), 3);
        let list = rows(
            "a.service enabled\nb.service disabled",
            "b.service loaded failed failed",
        );
        assert_eq!(list[0].0, "b.service");
        assert_eq!(list.len(), 2);
    }
}
