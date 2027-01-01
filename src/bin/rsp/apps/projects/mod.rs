use crate::core::{manager::*, preferences::*};
use crate::projects::{self, model::Access};
struct Projects;
pub fn launch() -> crate::plugins::Launch {
    crate::core::manager::launch::<Projects>()
}
impl Model for Projects {
    const TITLE: &'static str = "app.projects";
    const HEADER: &'static str = "projects.header";
    fn live(op: &str) -> bool {
        matches!(op, "logs" | "stats")
    }
    fn tabs(id: &str) -> &'static [&'static str] {
        if id.contains('/') {
            &["ship.overview", "ship.deployments", "ship.settings"]
        } else {
            &[]
        }
    }
    fn section(op: &str) -> usize {
        match op {
            "budget" | "domain" | "variable" | "reference" | "storage" => 2,
            "deploy" | "history" | "rollback" | "watch" | "unwatch" | "remove" => 1,
            "edit" | "page" | "peers" | "vpn" | "internal" | "public" | "lan" | "cloud-dns" => 2,
            _ => 0,
        }
    }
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
                Action("connector", "ship.connect"),
                Action("disconnect", "ship.disconnect"),
            ]
        } else {
            vec![
                Action("plan", "projects.plan"),
                Action("budget", "draft.budget"),
                Action("domain", "draft.domain"),
                Action("variable", "draft.variable"),
                Action("reference", "draft.reference"),
                Action("storage", "draft.storage"),
                Action("edit", "projects.edit"),
                Action("page", "starter.page"),
                Action("peers", "projects.peers"),
                Action("vpn", "projects.vpn"),
                Action("internal", "projects.internal"),
                Action("lan", "ship.lan"),
                Action("public", "projects.public"),
                Action("cloud-dns", "ship.dns"),
                Action("console", "ship.console"),
                Action("deploy", "projects.deploy"),
                Action("watch", "ship.watch"),
                Action("unwatch", "ship.unwatch"),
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
        match id {
            "+" => Self::extra(),
            "github" => Some(Action("github", "ship.github")),
            "import" => Some(Action("import", "ship.import")),
            "static" => Some(Action("static", "starter.static")),
            "echo" => Some(Action("echo", "starter.echo")),
            _ => None,
        }
    }
    fn field(op: &str) -> Option<&'static str> {
        match op {
            "budget" => Some("draft.limits"),
            "domain" => Some("draft.host"),
            "variable" => Some("draft.env"),
            "reference" => Some("draft.key"),
            "storage" => Some("draft.mount"),
            "static" | "echo" => Some("starter.id"),
            "github" => Some("ship.repo"),
            "import" => Some("ship.file"),
            "init" => Some("projects.init"),
            "connector" => Some("ship.token"),
            "cloud-dns" => Some("ship.zone"),
            "lan" => Some("ship.ip"),
            "secret" => Some("projects.value"),
            "vpn" => Some("projects.clients"),
            _ => None,
        }
    }
    fn secret(op: &str) -> bool {
        matches!(op, "secret" | "cloud-dns" | "connector")
    }
    fn mutable(op: &str) -> bool {
        !matches!(
            op,
            "status"
                | "inventory"
                | "plan"
                | "edit"
                | "page"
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
            "budget" | "domain" | "variable" | "reference" | "storage" => {
                projects::configure(id, op, value).map_err(err)?
            }
            "peers" => return crate::core::security::execute("status", ""),
            "list" => {
                let state = projects::call("status", "", "")
                    .unwrap_or_else(|_| tr("shield.unknown").into());
                let inventory = projects::call("list", "", "");
                let mut rows = vec![
                    Card::new(
                        "Docker",
                        "▦",
                        tr("projects.engine"),
                        &state,
                        tr("panel.docker"),
                        if state == "Docker active" {
                            MINT
                        } else {
                            MUTED
                        },
                    ),
                    Card::new(
                        "+",
                        "+",
                        tr("projects.new"),
                        "VPN",
                        tr("projects.init"),
                        accent(),
                    ),
                ];
                for (id, label, icon) in [
                    ("github", "ship.github", "↗"),
                    ("import", "ship.import", "▦"),
                    ("static", "starter.static", "▤"),
                    ("echo", "starter.echo", "⇄"),
                ] {
                    rows.push(Card::new(
                        id,
                        icon,
                        tr(label),
                        tr("starter.quick"),
                        tr(Self::field(id).unwrap()),
                        MINT,
                    ));
                }
                let mut ids = projects::local();
                if let Ok(lines) = &inventory {
                    for entry in lines.lines().filter_map(|s| s.split_whitespace().next()) {
                        if projects::model::target(entry).is_ok() && !ids.iter().any(|s| s == entry)
                        {
                            ids.push(entry.into())
                        }
                    }
                }
                ids.sort();
                for id in ids {
                    let live = inventory.as_ref().ok().and_then(|lines| {
                        lines
                            .lines()
                            .find_map(|s| s.strip_prefix(&id)?.strip_prefix("  "))
                    });
                    let badge = match live {
                        Some(v) => format!("{}  ·  {v}", tr("panel.live")),
                        None if inventory.is_err() => tr("shield.unknown").into(),
                        None => tr("panel.draft").into(),
                    };
                    let draft = projects::load(&id).ok();
                    let detail = draft
                        .as_ref()
                        .map(|a| {
                            format!(
                                "{:?} · {}\n{} × {} MiB · {} CPU · :{}",
                                a.access, a.hostname, a.replicas, a.memory_mib, a.cpu, a.port
                            )
                        })
                        .unwrap_or_else(|| tr("projects.help").into());
                    let mut card = Card::new(
                        &id,
                        if live.is_some() { "●" } else { "◇" },
                        &id,
                        &badge,
                        &detail,
                        if live.is_some() { MINT } else { MUTED },
                    );
                    if inventory.is_ok() && live.is_none() {
                        card.hidden.extend([
                            "logs",
                            "stats",
                            "info",
                            "stop",
                            "restart",
                            "start",
                            "console",
                            "remove",
                            "rollback",
                            "watch",
                            "unwatch",
                            "cloud-dns",
                        ]);
                    } else if let Some(state) = live {
                        card.hidden.push(if state.contains("Auto ↻") {
                            "watch"
                        } else {
                            "unwatch"
                        });
                        if !state.starts_with("Public ") {
                            card.hidden.push("cloud-dns")
                        }
                        if state.ends_with("Stopped") {
                            card.hidden.extend(["stop", "restart", "console", "stats"])
                        } else {
                            card.hidden.push("start")
                        }
                    }
                    if !draft.is_some_and(|a| a.static_site) {
                        card.hidden.push("page");
                    }
                    rows.push(card);
                }
                return Ok(Page::Cards(rows));
            }
            "static" | "echo" => {
                let key = projects::starters::starter(op, value.trim()).map_err(err)?;
                if op == "static" {
                    return Ok(Page::Edit(projects::starters::index(&key).map_err(err)?));
                }
            }
            "console" => return Ok(Page::Console(id.to_owned())),
            "github" => {
                let args: Vec<_> = value.split_whitespace().collect();
                let [app, repo, port] = args.as_slice() else {
                    return Err(tr("ship.repo").into());
                };
                let path = projects::delivery::github(app, repo, port).map_err(err)?;
                return Ok(Page::Report(vec![path, tr("ship.copy").into()]));
            }
            "import" => {
                let (scope, path) = value.split_once(' ').ok_or(tr("ship.file"))?;
                projects::delivery::import(scope, path).map_err(err)?;
            }
            "page" => {
                let file = projects::starters::index(id).map_err(err)?;
                if !file.is_file() {
                    return Err(tr("starter.static").into());
                }
                return Ok(Page::Edit(file));
            }
            "init" | "secret" => {
                let (key, data) = value
                    .trim_start()
                    .split_once(' ')
                    .ok_or_else(|| tr(Self::field(op).unwrap()).to_string())?;
                projects::call(op, key, data).map_err(err)?;
            }
            "edit" => return Ok(Page::Edit(projects::draft(id).map_err(err)?)),
            "vpn" | "public" | "internal" | "lan" => projects::policy(
                id,
                match op {
                    "vpn" => Access::Vpn,
                    "public" => Access::Public,
                    "lan" => Access::Lan,
                    _ => Access::Internal,
                },
                value,
            )
            .map_err(err)?,
            _ => {
                let output = projects::call(
                    if op == "inventory" { "list" } else { op },
                    if id == "Docker" { "" } else { id },
                    value,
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
    fn actions_are_translated_and_reachable() {
        for id in [
            "shop/prod/web",
            "Docker",
            "static",
            "echo",
            "github",
            "import",
        ] {
            for a in Projects::actions(id)
                .into_iter()
                .chain(Projects::direct(id))
            {
                assert_ne!(tr(a.1), a.1);
                if let Some(label) = Projects::field(a.0) {
                    assert_ne!(tr(label), label);
                }
                if id.contains('/') {
                    assert!(Projects::section(a.0) < Projects::tabs(id).len())
                }
            }
        }
    }
    #[test]
    fn policy_requires_confirmation() {
        assert!(Projects::mutable("public") && Projects::mutable("deploy"));
        assert!(Projects::secret("secret"));
        assert!(Projects::actions("demo/live/web")
            .iter()
            .any(|a| a.0 == "vpn"));
    }
}
