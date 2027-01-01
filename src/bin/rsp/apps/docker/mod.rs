use crate::core::{manager::*, preferences::*};
use crate::projects;
struct Docker;
pub fn launch() -> crate::plugins::Launch {
    crate::core::manager::launch::<Docker>()
}
const VIEWS: [(&str, &str, &str); 6] = [
    ("containers", "docker.containers", "▥"),
    ("usage", "docker.usage", "▂"),
    ("images", "docker.images", "◈"),
    ("volumes", "docker.volumes", "▤"),
    ("networks", "docker.networks", "⇄"),
    ("space", "docker.space", "◉"),
];
impl Model for Docker {
    const TITLE: &'static str = "app.docker";
    const HEADER: &'static str = "projects.header";
    fn actions(id: &str) -> Vec<Action> {
        if id == "engine" {
            vec![
                Action("status", "projects.status"),
                Action("setup", "projects.setup"),
                Action("wake", "projects.wake"),
                Action("sleep", "projects.sleep"),
                Action("cleanup", "docker.clean"),
            ]
        } else {
            vec![
                Action("stats", "projects.stats"),
                Action("logs", "projects.logs"),
                Action("console", "ship.console"),
                Action("restart", "projects.restart"),
                Action("stop", "projects.stop"),
                Action("start", "projects.start"),
            ]
        }
    }
    fn direct(id: &str) -> Option<Action> {
        VIEWS.iter().find(|v| v.0 == id).map(|v| Action(v.0, v.1))
    }
    fn mutable(op: &str) -> bool {
        matches!(
            op,
            "cleanup" | "setup" | "wake" | "sleep" | "stop" | "start" | "restart" | "console"
        )
    }
    fn live(op: &str) -> bool {
        matches!(op, "usage" | "logs" | "stats")
    }
    fn run(id: &str, op: &str, _: &str) -> ResultPage {
        if op == "list" {
            let status = projects::call("status", "", "").map_err(|e| e.to_string())?;
            let mut rows = vec![Card::new(
                "engine",
                "▣",
                "Docker",
                &status,
                tr("panel.docker"),
                accent(),
            )];
            for (key, label, icon) in VIEWS {
                rows.push(Card::new(
                    key,
                    icon,
                    tr(label),
                    if key == "usage" { "↻ 5 s" } else { "Docker" },
                    tr("panel.choose"),
                    accent(),
                ));
            }
            for row in projects::call("list", "", "")
                .map_err(|e| e.to_string())?
                .lines()
            {
                if let Some((id, status)) = row.split_once("  ") {
                    rows.push(Card::new(id, "◇", id, status, tr("projects.help"), MINT))
                }
            }
            return Ok(Page::Cards(rows));
        }
        if op == "console" {
            return Ok(Page::Console(id.into()));
        }
        let v = projects::call(op, if id.contains('/') { id } else { "" }, "")
            .map_err(|e| e.to_string())?;
        if Self::mutable(op) {
            Ok(Page::Done)
        } else {
            Ok(Page::Report(if v.is_empty() {
                vec![tr("panel.empty").into()]
            } else {
                v.lines().map(String::from).collect()
            }))
        }
    }
}
