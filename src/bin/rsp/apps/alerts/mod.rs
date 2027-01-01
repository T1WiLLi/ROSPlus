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
                Card::new(
                    "toggle",
                    "◉",
                    label("toggle"),
                    tr(if active {
                        "shield.on"
                    } else if c.enabled {
                        "shield.timer"
                    } else {
                        "shield.off"
                    }),
                    tr("alerts.header"),
                    if active { MINT } else { MUTED },
                ),
                Card::new(
                    "url",
                    "↗",
                    label("url"),
                    tr(if c.url.is_empty() {
                        "panel.missing"
                    } else {
                        "panel.hidden"
                    }),
                    tr("alerts.paste"),
                    TEXT,
                ),
                Card::new("test", "▶", label("test"), "POST", "Webhook", accent()),
            ];
            if active || !c.enabled {
                v[0].switches.push(("toggle", active));
            }
            for (i, id) in NAMES.iter().enumerate() {
                let missing = i >= 4 && !installed();
                let n = c.limits[i];
                let state = if missing {
                    tr("mgr.locked").to_owned()
                } else if n == 0 {
                    tr("shield.off").into()
                } else {
                    format!(
                        "{}    {n} {}",
                        tr("panel.limit"),
                        ["%", "MiB", "%", "Mbit/s", "/ 5 min", "/ 5 min"][i]
                    )
                };
                let detail = if matches!(i, 0 | 2) {
                    let fill = (n.min(100) / 5) as usize;
                    format!(
                        "{}{}   {n}%\n{}",
                        "━".repeat(fill),
                        "─".repeat(20 - fill),
                        tr("alerts.header")
                    )
                } else {
                    tr("alerts.header").into()
                };
                v.push(Card::new(
                    id,
                    ["▥", "▤", "◫", "⇅", "◆", "↻"][i],
                    label(id),
                    &state,
                    &detail,
                    if missing || n == 0 { MUTED } else { MINT },
                ));
            }
            return Ok(Page::Cards(v));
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
