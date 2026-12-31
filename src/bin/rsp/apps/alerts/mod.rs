use crate::core::{alerts::*, manager::*, preferences::*};
struct Alerts;
pub fn launch() -> crate::plugins::Launch {
    crate::core::manager::launch::<Alerts>()
}
fn action(id: &str) -> Action {
    match id {
        "url" => Action("url", "alerts.url"),
        "test" => Action("test", "alerts.test"),
        "toggle" => Action("toggle", "alerts.toggle"),
        "cpu" => Action("cpu", "alerts.cpu"),
        "ram" => Action("ram", "alerts.ram"),
        "disk" => Action("disk", "alerts.disk"),
        "traffic" => Action("traffic", "alerts.traffic"),
        "ssh" => Action("ssh", "alerts.ssh"),
        _ => Action("restart", "alerts.restart"),
    }
}
impl Model for Alerts {
    const TITLE: &'static str = "app.alerts";
    const HEADER: &'static str = "alerts.header";
    fn actions(_: &str) -> Vec<Action> {
        vec![]
    }
    fn direct(id: &str) -> Option<Action> {
        Some(action(id))
    }
    fn field(verb: &str) -> Option<&'static str> {
        match verb {
            "test" | "toggle" => None,
            "url" => Some("alerts.paste"),
            _ => Some("alerts.number"),
        }
    }
    fn run(id: &str, verb: &str, value: &str) -> ResultPage {
        let mut c = load().map_err(|_| invalid())?;
        let label = |id: &str| tr(action(id).1);
        if verb == "list" {
            let active = running() && c.enabled;
            let mut v = vec![
                Item(
                    "url".into(),
                    format!(
                        "  {}   {}",
                        label("url"),
                        if c.url.is_empty() {
                            "—"
                        } else {
                            "••••••••"
                        }
                    ),
                    TEXT,
                ),
                Item(
                    "toggle".into(),
                    format!(
                        "  {}   {}",
                        label("toggle"),
                        if active {
                            "● ON"
                        } else if c.enabled {
                            "!"
                        } else {
                            "○ OFF"
                        }
                    ),
                    if active { MINT } else { PINK },
                ),
                Item("test".into(), format!("  › {}", label("test")), accent()),
            ];
            for (i, id) in NAMES.iter().enumerate() {
                let missing = i >= 4 && !installed();
                v.push(Item(
                    id.to_string(),
                    format!(
                        "  {:<33} {:>5}  {}",
                        label(id),
                        c.limits[i],
                        if missing { tr("mgr.locked") } else { "" }
                    ),
                    if missing { MUTED } else { TEXT },
                ));
            }
            return Ok(Page::Rows(v));
        }
        match verb {
            "url"
                if value.starts_with("https://")
                    && value.len() > 8
                    && !value.chars().any(char::is_whitespace) =>
            {
                c.url = value.into();
                c.enabled = false
            }
            "toggle" if !c.url.is_empty() => c.enabled = !c.enabled,
            "test" if !c.url.is_empty() => {
                return if send(&c.url, "test", "test", 0) {
                    Ok(Page::Report(vec![tr("alerts.ok").into()]))
                } else {
                    Err(tr("alerts.failure").into())
                }
            }
            _ => {
                let i = NAMES.iter().position(|n| *n == id).ok_or_else(invalid)?;
                c.limits[i] = value
                    .parse::<u64>()
                    .ok()
                    .filter(|n| *n <= MAX[i])
                    .ok_or_else(invalid)?;
            }
        }
        crate::core::alerts::save(&c)
            .and_then(|_| start())
            .map_err(|_| invalid())?;
        Ok(Page::Done)
    }
}
