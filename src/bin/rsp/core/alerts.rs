//! Opt-in user worker. One lock per account, no TCP listener.
use super::{
    metrics::Meter,
    preferences::{read_regular, tr},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Config {
    pub url: String,
    pub enabled: bool,
    pub limits: [u64; 6],
}
pub const NAMES: [&str; 6] = ["cpu", "ram", "disk", "traffic", "ssh", "restart"];
pub const MAX: [u64; 6] = [100, 65536, 100, 10000, 1000, 1000];
impl Default for Config {
    fn default() -> Self {
        Self {
            url: String::new(),
            enabled: false,
            limits: [95, 150, 85, 50, 8, 5],
        }
    }
}
fn path(name: &str) -> io::Result<PathBuf> {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(format!(".rsp-alerts.{name}")))
        .ok_or_else(|| io::Error::other("HOME"))
}
pub fn load() -> io::Result<Config> {
    match read_regular(&path("json")?, 16384) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e),
    }
}
pub fn save(c: &Config) -> io::Result<()> {
    let tmp = path(&format!("tmp-{}", std::process::id()))?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let res = (|| {
        f.write_all(&serde_json::to_vec(c)?)?;
        f.sync_all()?;
        fs::rename(&tmp, path("json")?)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}
pub fn send(url: &str, event: &str, state: &str, value: u64) -> bool {
    let payload = serde_json::json!({"source":"ROSPlus","event":event,"state":state,"value":value});
    ureq::AgentBuilder::new()
        .https_only(true)
        .timeout(Duration::from_secs(6))
        .redirects(0)
        .build()
        .post(url)
        .set("Content-Type", "application/json")
        .send_string(&payload.to_string())
        .is_ok_and(|res| (200..300).contains(&res.status()))
}
pub fn start() -> io::Result<()> {
    if !load()?.enabled || running() {
        return Ok(());
    }
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("watch")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Disconnect the worker from the remote PTY before exec.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let mut child = cmd.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn running() -> bool {
    fs::File::open(path("lock").unwrap_or_default()).is_ok_and(|f| f.try_lock().is_err())
}
#[derive(Default, Clone, Copy)]
struct Rule {
    hits: u8,
    sent: bool,
    delay: u8,
    failures: u8,
}
impl Rule {
    fn update(&mut self, high: bool, wait: u8, post: impl FnOnce(&str) -> bool) {
        self.hits = if high { self.hits.saturating_add(1) } else { 0 };
        let active = self.hits >= wait;
        if active == self.sent {
            self.failures = 0;
            self.delay = 0;
            return;
        }
        if self.delay > 0 {
            self.delay -= 1;
            return;
        }
        if post(if active { "alert" } else { "resolved" }) {
            self.sent = active;
            self.failures = 0
        } else {
            self.failures = (self.failures + 1).min(5);
            self.delay = (1 << self.failures) - 1
        }
    }
}
pub fn counts() -> Option<[u64; 2]> {
    if !installed() {
        return None;
    }
    let o = crate::admin("manage")
        .args(["counts", "system"])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    let mut v = std::str::from_utf8(&o.stdout).ok()?.split_whitespace();
    Some([v.next()?.parse().ok()?, v.next()?.parse().ok()?])
}
pub fn installed() -> bool {
    std::path::Path::new("/usr/local/lib/rosplus/manage").is_file()
}
pub fn watch() -> io::Result<()> {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path("lock")?)?;
    if lock.try_lock().is_err() {
        return Ok(());
    }
    let mut meter = Meter::default();
    meter.sample();
    let mut rules = [Rule::default(); 6];
    let mut before = load()?;
    while before.enabled {
        std::thread::sleep(Duration::from_secs(30));
        let c = load()?;
        if !c.enabled {
            break;
        }
        if c.url != before.url {
            rules = [Rule::default(); 6]
        }
        let s = meter.sample();
        let logs = counts();
        let [ssh, restarts] = logs.unwrap_or_default();
        let values = [
            s.cpu.round() as u64,
            s.ram_available / 1048576,
            100 * s.disk_used / s.disk_total.max(1),
            s.rx_bps / 125000,
            ssh,
            restarts,
        ];
        for (i, rule) in rules.iter_mut().enumerate() {
            if c.limits[i] == 0 || i >= 4 && logs.is_none() || i == 2 && s.disk_total == 0 {
                continue;
            }
            let high = if i == 1 {
                values[i] < c.limits[i]
            } else {
                values[i] >= c.limits[i]
            };
            let threshold = [4, 4, 2, 2, 1, 1][i];
            let was_active = rule.hits >= threshold;
            rule.update(high, threshold, |state| {
                send(&c.url, NAMES[i], state, values[i])
            });
            let active = rule.hits >= threshold;
            if active != was_active {
                use crate::plugins::notifications::{Level, Notification};
                let (level, key) = if active {
                    (Level::Warning, "notifications.alert")
                } else {
                    (Level::Success, "notifications.resolved")
                };
                let _ = Notification::new("app.alerts", level, key)
                    .detail(&format!("{} · {}", NAMES[i], values[i]))
                    .send();
            }
        }
        before = c;
    }
    Ok(())
}
pub fn invalid() -> String {
    tr("alerts.invalid").to_owned()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_and_recovery() {
        let mut r = Rule::default();
        let mut events = vec![];
        for high in [true, true, true, true, true, false, false] {
            r.update(high, 2, |s| {
                events.push(s.to_owned());
                events.len() > 1
            })
        }
        assert_eq!(events, ["alert", "alert", "resolved"]);
    }
    #[test]
    fn default_off() {
        assert!(!Config::default().enabled);
    }
}
