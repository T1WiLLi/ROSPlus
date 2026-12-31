use super::*;
use crate::core::operations::Operation;
use crate::releases::{self, Release};
use std::sync::mpsc::{self, Receiver, Sender};

pub(super) enum Task {
    Inspect,
    Install(Release),
    Apply(String),
    Confirm,
}
pub(super) enum Event {
    Phase(&'static str),
    Bytes(u64, u64),
    Finished(Result<State, String>),
}
pub(super) enum State {
    Checking,
    Current,
    Available(Release),
    Ready(String),
    AdvancedOnly,
    Reload,
    Pending,
    Done,
    Error(String),
}
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn parse_check(lines: &[String]) -> Result<Option<State>, String> {
    let bad = || tr("upgrade.unexpected").to_string();
    let installed = lines
        .first()
        .and_then(|s| s.strip_prefix("ROSPlus "))
        .ok_or_else(bad)?;
    let summary = lines.get(1).ok_or_else(bad)?;
    if summary.starts_with("Pending:") {
        return Ok(Some(if installed == VERSION {
            State::Pending
        } else {
            State::Reload
        }));
    }
    if installed != VERSION {
        return Ok(Some(State::Reload));
    }
    if summary == "No staged release" {
        return Ok(None);
    }
    // Accept only the desktop and its optional, signed management helper.
    // APT, kernel and other payloads must go through advanced inspection.
    if let Some(summary) = summary.strip_prefix("ROSPlus ") {
        for (suffix, want) in [
            (" · 1 files", &["rsp"][..]),
            (" · 2 files", &["rsp", "rsp-manage"][..]),
        ] {
            if let Some(version) = summary.strip_suffix(suffix) {
                let files = lines[2..]
                    .iter()
                    .map(|l| l.split_whitespace().next().unwrap_or(""));
                if files.eq(want.iter().copied()) {
                    return Ok(Some(State::Ready(version.to_owned())));
                }
            }
        }
    }
    Ok(Some(State::AdvancedOnly))
}

fn checked_apply(
    version: &str,
    mut run: impl FnMut(Operation) -> Result<Vec<String>, String>,
) -> Result<State, String> {
    if !matches!(parse_check(&run(Operation::Check)?)?,Some(State::Ready(v)) if v==version) {
        return Err(tr("upgrade.changed").into());
    }
    run(Operation::Apply)?;
    let lines = run(Operation::Check)?;
    if lines.first() != Some(&format!("ROSPlus {version}"))
        || !lines.get(1).is_some_and(|s| s.starts_with("Pending:"))
    {
        return Err(tr("upgrade.unexpected").into());
    }
    Ok(State::Reload)
}

impl Task {
    pub(super) fn spawn(self) -> Receiver<Event> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = self.run(&tx);
            let _ = tx.send(Event::Finished(result));
        });
        rx
    }
    fn run(self, tx: &Sender<Event>) -> Result<State, String> {
        let phase = |key| {
            let _ = tx.send(Event::Phase(key));
        };
        let run = |op: Operation| {
            phase(match op {
                Operation::Apply => "upgrade.applying",
                Operation::Confirm => "upgrade.confirming",
                _ => "upgrade.verifying",
            });
            op.output()
        };
        match self {
            Self::Inspect => {
                if let Some(state) = parse_check(&Operation::Check.output()?)? {
                    return Ok(state);
                }
                phase("upgrade.github");
                match releases::latest()? {
                    Some(r) if r.newer() => Ok(State::Available(r)),
                    Some(_) => Ok(State::Current),
                    None => Err(tr("release.none").into()),
                }
            }
            Self::Install(r) => {
                if parse_check(&Operation::Check.output()?)?.is_some() {
                    return Err(tr("upgrade.changed").into());
                }
                phase("upgrade.downloading");
                releases::download(&r, |done, total| {
                    let _ = tx.send(Event::Bytes(done, total));
                    if done == total {
                        phase("upgrade.verifying")
                    }
                })?;
                checked_apply(&r.tag_name[1..], run)
            }
            Self::Apply(version) => checked_apply(&version, run),
            Self::Confirm => {
                if !matches!(
                    parse_check(&Operation::Check.output()?)?,
                    Some(State::Pending)
                ) {
                    return Err(tr("upgrade.changed").into());
                }
                run(Operation::Confirm)?;
                Ok(State::Done)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn status(summary: &str) -> Vec<String> {
        vec![format!("ROSPlus {VERSION}"), summary.into()]
    }
    #[test]
    fn accepts_only_the_exact_management_pair() {
        let mut lines = status("ROSPlus 9.0.0 · 2 files");
        lines.extend(["rsp  4000".into(), "rsp-manage  8000".into()]);
        assert!(matches!(parse_check(&lines), Ok(Some(State::Ready(_)))));
        lines[3] = "rsp-admin  8000".into();
        assert!(matches!(parse_check(&lines), Ok(Some(State::AdvancedOnly))));
    }
    #[test]
    fn never_apply_a_different_or_incomplete_package() {
        for summary in [
            "ROSPlus 8.0.0 · 1 files",
            "ROSPlus 9.0.0 · 2 files",
            "No staged release",
            "Pending: rsp confirm / rsp rollback",
        ] {
            let result = checked_apply("9.0.0", |op| {
                assert_eq!(op, Operation::Check);
                let mut lines = status(summary);
                lines.push("rsp  4000".into());
                Ok(lines)
            });
            assert!(result.is_err());
        }
    }
    #[test]
    fn verifies_before_and_after_install_and_waits_for_user() {
        let mut calls = Vec::new();
        let result = checked_apply("9.0.0", |op| {
            calls.push(op);
            Ok(match calls.len() {
                1 => {
                    let mut lines = status("ROSPlus 9.0.0 · 1 files");
                    lines.push("rsp  4000".into());
                    lines
                }
                2 => vec![],
                _ => vec![
                    "ROSPlus 9.0.0".into(),
                    "Pending: rsp confirm / rsp rollback".into(),
                ],
            })
        });
        assert!(matches!(result, Ok(State::Reload)));
        assert_eq!(
            calls,
            [Operation::Check, Operation::Apply, Operation::Check]
        );
        assert!(matches!(
            parse_check(&status("Pending: rsp confirm / rsp rollback")),
            Ok(Some(State::Pending))
        ));
    }
}
