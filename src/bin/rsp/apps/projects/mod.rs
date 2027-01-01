use crate::core::{manager::*, preferences::*};
use crate::projects::{self, model::Access};
struct Projects;
pub fn launch() -> crate::plugins::Launch {
    crate::core::manager::launch::<Projects>()
}
impl Model for Projects {
    const TITLE: &'static str = "app.projects";
    const HEADER: &'static str = "projects.header";
    fn actions(id: &str) -> Vec<Action> {
        if id == "Docker" {
            vec![
                Action("status", "projects.status"),
                Action("setup", "projects.setup"),
                Action("wake", "projects.wake"),
                Action("sleep", "projects.sleep"),
                Action("ca", "projects.ca"),
                Action("inventory", "projects.inventory"),
                Action("secret", "projects.secret"),
            ]
        } else {
            vec![
                Action("plan", "projects.plan"),
                Action("edit", "projects.edit"),
                Action("peers", "projects.peers"),
                Action("vpn", "projects.vpn"),
                Action("internal", "projects.internal"),
                Action("public", "projects.public"),
                Action("deploy", "projects.deploy"),
                Action("info", "projects.info"),
                Action("stats", "projects.stats"),
                Action("logs", "projects.logs"),
                Action("history", "projects.history"),
                Action("stop", "projects.stop"),
                Action("start", "projects.start"),
                Action("restart", "projects.restart"),
                Action("rollback", "projects.rollback"),
                Action("remove", "projects.remove"),
            ]
        }
    }
    fn subtitle(id: &str) -> String {
        if id == "Docker" {
            tr("common.back").into()
        } else {
            tr("projects.help").into()
        }
    }
    fn extra() -> Option<Action> {
        Some(Action("init", "projects.new"))
    }
    fn direct(id: &str) -> Option<Action> {
        (id == "+").then_some(Action("init", "projects.new"))
    }
    fn field(op: &str) -> Option<&'static str> {
        match op {
            "init" => Some("projects.init"),
            "secret" => Some("projects.value"),
            "vpn" => Some("projects.clients"),
            _ => None,
        }
    }
    fn secret(op: &str) -> bool {
        op == "secret"
    }
    fn mutable(op: &str) -> bool {
        !matches!(
            op,
            "status"
                | "inventory"
                | "plan"
                | "edit"
                | "stats"
                | "logs"
                | "history"
                | "info"
                | "ca"
                | "peers"
        )
    }
    fn run(id: &str, op: &str, value: &str) -> ResultPage {
        let err = |e: Box<dyn std::error::Error>| e.to_string();
        match op {
            "peers" => return crate::core::security::execute("status", ""),
            "list" => {
                let mut rows = vec![
                    Item(
                        "Docker".into(),
                        format!("  ▦  {}", tr("projects.engine")),
                        MINT,
                    ),
                    Item("+".into(), format!("  +  {}", tr("projects.new")), TEXT),
                ];
                rows.extend(
                    projects::local()
                        .into_iter()
                        .map(|id| Item(id.clone(), format!("  ›  {id}"), TEXT)),
                );
                return Ok(Page::Rows(rows));
            }
            "init" | "secret" => {
                let (key, data) = value
                    .trim_start()
                    .split_once(' ')
                    .ok_or_else(|| tr(Self::field(op).unwrap()).to_string())?;
                projects::call(op, key, data).map_err(err)?;
            }
            "edit" => return Ok(Page::Edit(projects::draft(id).map_err(err)?)),
            "vpn" | "public" | "internal" => projects::policy(
                id,
                match op {
                    "vpn" => Access::Vpn,
                    "public" => Access::Public,
                    _ => Access::Internal,
                },
                value,
            )
            .map_err(err)?,
            _ => {
                let output = projects::call(
                    if op == "inventory" { "list" } else { op },
                    if id == "Docker" { "" } else { id },
                    "",
                )
                .map_err(err)?;
                if !Self::mutable(op) {
                    return Ok(Page::Report(output.lines().map(String::from).collect()));
                }
            }
        }
        Ok(Page::Done)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy_requires_confirmation() {
        assert!(Projects::mutable("public") && Projects::mutable("deploy"));
        assert!(Projects::secret("secret"));
        assert!(Projects::actions("demo/live/web")
            .iter()
            .any(|a| a.0 == "vpn"));
    }
}
