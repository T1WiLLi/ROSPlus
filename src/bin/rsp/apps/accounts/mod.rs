use crate::core::{manager::*, metrics::safe, operations::manage, preferences::*};
struct Accounts;
pub fn launch() -> crate::plugins::Launch {
    crate::core::manager::launch::<Accounts>()
}
impl Model for Accounts {
    const TITLE: &'static str = "app.accounts";
    const HEADER: &'static str = "acct.header";
    fn extra() -> Option<Action> {
        Some(Action("create", "acct.create"))
    }
    fn field(verb: &str) -> Option<&'static str> {
        match verb {
            "create" => Some("acct.name"),
            "key" => Some("acct.key"),
            _ => None,
        }
    }
    fn actions(id: &str) -> Vec<Action> {
        let mut a = vec![Action("info", "mgr.info")];
        if id.starts_with("rsp-") {
            a.extend([
                Action("key", "acct.replace"),
                Action("revoke", "acct.revoke"),
            ]);
        }
        a
    }
    fn run(id: &str, verb: &str, value: &str) -> ResultPage {
        match verb {
            "list" => {
                let users = std::fs::read_to_string("/etc/passwd").map_err(|e| e.to_string())?;
                let rows = users
                    .lines()
                    .filter_map(|l| {
                        let v: Vec<_> = l.split(':').collect();
                        let uid = v.get(2)?.parse::<u32>().ok()?;
                        if uid != 0 && !(1000..60000).contains(&uid) {
                            return None;
                        }
                        let key = if v[0].starts_with("rsp-")
                            && std::path::Path::new("/etc/rosplus/agents")
                                .join(v[0])
                                .is_file()
                        {
                            "●"
                        } else {
                            "·"
                        };
                        Some(Item(
                            v[0].into(),
                            format!(" {uid:>5}  {key}  {:<21} {}", safe(v[0]), safe(v.get(6)?)),
                            if key == "●" { MINT } else { TEXT },
                        ))
                    })
                    .collect();
                Ok(Page::Rows(rows))
            }
            "info" => {
                let out = std::process::Command::new("/usr/bin/id")
                    .args(["--", id])
                    .output()
                    .map_err(|e| e.to_string())?;
                Ok(Page::Report(vec![
                    safe(&String::from_utf8_lossy(&out.stdout)),
                    tr("acct.scope").into(),
                ]))
            }
            "create" => manage("create", value, ""),
            _ => manage(verb, id, value),
        }
    }
}
