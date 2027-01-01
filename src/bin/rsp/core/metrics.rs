use serde::Serialize;
use std::{collections::HashMap, fs, time::Instant};
fn read(p: &str) -> String {
    fs::read_to_string(p).unwrap_or_default()
}
fn num(s: Option<&str>) -> u64 {
    s.and_then(|v| v.parse().ok()).unwrap_or_default()
}
#[derive(Default, Serialize, Clone)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub rss: u64,
    pub cpu: f64,
    pub state: String,
    pub threads: u64,
    pub parent: u32,
    pub started: u64,
}
#[derive(Default, Serialize)]
pub struct Status {
    #[serde(skip)]
    pub link: super::interface::Interface,
    pub version: &'static str,
    pub hostname: String,
    pub kernel: String,
    pub uptime: u64,
    pub cpu: f64,
    pub cores: Vec<f64>,
    pub load: String,
    pub temp: Option<f64>,
    pub ram_total: u64,
    pub ram_available: u64,
    pub ram_used: u64,
    pub disk_total: u64,
    pub disk_available: u64,
    pub disk_used: u64,
    pub interface: String,
    pub wifi_dbm: Option<i32>,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub processes: Vec<Proc>,
}
pub fn safe(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(350).collect()
}
fn cpu(f: &str) -> (u64, u64) {
    let v: Vec<u64> = f
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|s| s.parse().ok())
        .collect();
    (v.iter().sum(), v.get(3..5).unwrap_or_default().iter().sum())
}
fn net() -> (String, u64, u64) {
    let dev = read("/proc/net/route")
        .lines()
        .skip(1)
        .find_map(|l| {
            let mut a = l.split_whitespace();
            let d = a.next()?;
            (a.next()? == "00000000").then(|| safe(d))
        })
        .unwrap_or_else(|| "wlan0".into());
    let count = |k| {
        read(&format!("/sys/class/net/{dev}/statistics/{k}_bytes"))
            .trim()
            .parse()
            .unwrap_or(0)
    };
    (dev.clone(), count("rx"), count("tx"))
}
fn disk() -> (u64, u64, u64) {
    let mut d = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // statvfs initializes d on success. All supported targets are 64-bit Linux.
    unsafe {
        if libc::statvfs(c"/".as_ptr(), d.as_mut_ptr()) != 0 {
            return (0, 0, 0);
        }
        let d = d.assume_init();
        (
            d.f_blocks * d.f_frsize,
            d.f_bavail * d.f_frsize,
            (d.f_blocks - d.f_bfree) * d.f_frsize,
        )
    }
}
fn stat(line: &str) -> Option<(Proc, u64, u64)> {
    let (a, b) = line.rsplit_once(") ")?;
    let (p, name) = a.split_once(" (")?;
    let v: Vec<_> = b.split_whitespace().collect();
    let pages = v.get(21)?.parse::<u64>().ok()?;
    let ticks = v.get(11)?.parse::<u64>().ok()? + v.get(12)?.parse::<u64>().ok()?;
    Some((
        Proc {
            pid: p.parse().ok()?,
            name: safe(name),
            rss: pages * 4096,
            state: v.first()?.to_string(),
            threads: v[17].parse().ok()?,
            parent: v[1].parse().ok()?,
            started: v[19].parse().ok()?,
            cpu: 0.0,
        },
        ticks,
        v.get(19)?.parse().ok()?,
    ))
}
#[derive(Default)]
pub struct Meter {
    last: Option<Instant>,
    cores: Vec<(u64, u64)>,
    total: u64,
    idle: u64,
    rx: u64,
    tx: u64,
    ticks: HashMap<(u32, u64), u64>,
}
impl Meter {
    pub fn sample(&mut self) -> Status {
        let now = Instant::now();
        let secs = self
            .last
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(1.)
            .max(0.001);
        let counters = read("/proc/stat");
        let (total, idle) = cpu(&counters);
        let cores: Vec<_> = counters
            .lines()
            .skip(1)
            .take_while(|l| l.starts_with("cpu"))
            .map(cpu)
            .collect();
        let usage = cores
            .iter()
            .enumerate()
            .map(|(i, &(t, id))| {
                let (pt, pi) = self.cores.get(i).copied().unwrap_or_default();
                let dt = t.saturating_sub(pt).max(1);
                100. * dt.saturating_sub(id.saturating_sub(pi)) as f64 / dt as f64
            })
            .collect();
        let dt = total.saturating_sub(self.total).max(1);
        let (interface, rx, tx) = net();
        let wifi_dbm = read("/proc/net/wireless").lines().find_map(|line| {
            let (key, data) = line.split_once(':')?;
            if key.trim() != interface {
                return None;
            }
            data.split_whitespace()
                .nth(2)?
                .trim_end_matches('.')
                .parse()
                .ok()
        });
        let mut processes = vec![];
        let mut ticks = HashMap::new();
        for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().parse::<u32>().is_err() {
                continue;
            }
            if let Some((mut p, c, start)) = fs::read_to_string(e.path().join("stat"))
                .ok()
                .and_then(|s| stat(&s))
            {
                let k = (p.pid, start);
                p.cpu =
                    100. * c.saturating_sub(*self.ticks.get(&k).unwrap_or(&c)) as f64 / dt as f64;
                ticks.insert(k, c);
                if p.rss > 0 {
                    processes.push(p)
                }
            }
        }
        processes.sort_unstable_by_key(|p| std::cmp::Reverse(p.rss));
        let mem = read("/proc/meminfo");
        let field = |key: &str| {
            num(mem
                .lines()
                .find_map(|l| l.strip_prefix(key))
                .and_then(|s| s.split_whitespace().next()))
                * 1024
        };
        let ram_total = field("MemTotal:");
        let ram_available = field("MemAvailable:");
        let (disk_total, disk_available, disk_used) = disk();
        let sample = Status {
            link: super::interface::Interface::read(&interface),
            cores: usage,
            load: read("/proc/loadavg")
                .split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join("  "),
            version: env!("CARGO_PKG_VERSION"),
            hostname: safe(&read("/proc/sys/kernel/hostname")),
            kernel: safe(&read("/proc/sys/kernel/osrelease")),
            uptime: num(read("/proc/uptime").split('.').next()),
            cpu: 100. * dt.saturating_sub(idle.saturating_sub(self.idle)) as f64 / dt as f64,
            temp: read("/sys/class/thermal/thermal_zone0/temp")
                .trim()
                .parse::<f64>()
                .ok()
                .map(|v| v / 1000.),
            ram_total,
            ram_available,
            ram_used: ram_total.saturating_sub(ram_available),
            disk_total,
            disk_available,
            disk_used,
            interface,
            wifi_dbm,
            rx_bytes: rx,
            tx_bytes: tx,
            rx_bps: if self.last.is_none() {
                0
            } else {
                (rx.saturating_sub(self.rx) as f64 / secs) as u64
            },
            tx_bps: if self.last.is_none() {
                0
            } else {
                (tx.saturating_sub(self.tx) as f64 / secs) as u64
            },
            processes,
        };
        *self = Self {
            cores,
            last: Some(now),
            total,
            idle,
            rx,
            tx,
            ticks,
        };
        sample
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proc_fields() {
        let (p, t, s) =
            stat("123 (a ) name) S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21").unwrap();
        assert_eq!(
            (p.name.as_str(), p.rss, t, s),
            ("a ) name", 21 * 4096, 23, 19)
        );
    }
    #[test]
    fn real_sample() {
        let s = Meter::default().sample();
        assert!(s.ram_total > 0 && s.disk_total > 0 && !s.processes.is_empty());
    }
}
