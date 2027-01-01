use super::{engine::*, *};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
#[derive(Serialize, Deserialize, Clone)]
pub struct Service {
    pub current: Revision,
    pub previous: Option<Revision>,
    pub stopped: bool,
}
pub type Fleet = BTreeMap<String, Service>;
use super::proxy::sync;
fn commit(before: &Fleet, after: &Fleet) -> Result<()> {
    fs::write("next", serde_json::to_vec(after)?)?;
    if let Err(e) = sync(after).and_then(|_| Ok(fs::rename("next", "fleet.json")?)) {
        sync(before).map_err(|_| "Route recovery failed. Check ingress")?;
        return Err(e);
    }
    Ok(())
}
fn allocate(f: &Fleet, id: &str, app: App) -> Result<Revision> {
    let mut leases: BTreeMap<String, u8> = if Path::new("leases").exists() {
        serde_json::from_slice(&fs::read("leases")?)?
    } else {
        BTreeMap::new()
    };
    let subnet = if let Some(n) = leases.get(scope(id)) {
        *n
    } else {
        let n = (1..=254)
            .find(|n| !leases.values().any(|v| v == n))
            .ok_or("No available network")?;
        leases.insert(scope(id).into(), n);
        fs::write("leases.next", serde_json::to_vec(&leases)?)?;
        fs::rename("leases.next", "leases")?;
        n
    };
    let (slot, index) = if let Some(old) = f.get(id) {
        (1 - old.current.slot, old.current.index)
    } else {
        (
            0,
            (0..15)
                .find(|i| {
                    !f.values()
                        .any(|s| s.current.subnet == subnet && s.current.index == *i)
                })
                .ok_or("Environment full")?,
        )
    };
    Ok(Revision {
        app,
        digest: String::new(),
        slot,
        index,
        subnet,
    })
}
fn available() -> Result<u64> {
    let data = fs::read_to_string("/proc/meminfo")?;
    Ok(data
        .lines()
        .find_map(|l| l.strip_prefix("MemAvailable:"))
        .and_then(|v| v.split_whitespace().next())
        .ok_or("Missing memory data")?
        .parse::<u64>()?
        / 1024)
}
fn deploy(
    f: &Fleet,
    id: &str,
    manifest: Option<App>,
    rollback: bool,
    files: Option<starters::Site>,
) -> Result<String> {
    let old = f.get(id);
    let mut r = if rollback {
        let saved = old.ok_or("Unknown app")?;
        let mut r = saved.previous.clone().ok_or("No previous revision")?;
        let current = &saved.current.app;
        r.app.access = current.access;
        r.app.lan_ip = current.lan_ip;
        r.app.clients = current.clients.clone();
        r.app.hostname = current.hostname.clone();
        r.app.env = current.env.clone();
        r.app.secrets = current.secrets.clone();
        r
    } else {
        let mut app = manifest.ok_or("Missing manifest")?;
        app.snapshot = None;
        app.validate(id)?;
        allocate(f, id, app)?
    };
    r.app.validate(id)?;
    super::proxy::preflight(&r.app)?;
    check(
        !f.iter()
            .any(|(k, s)| k != id && s.current.app.hostname == r.app.hostname),
        "Hostname already reserved",
    )?;
    for key in r.app.secrets.values() {
        check(Path::new("secrets").join(key).is_file(), "Missing secret")?;
    }
    r.app.budget(available()?)?;
    if !rollback {
        r.digest = pull(&r.app.image)?;
    }
    ensure_network(id, r.subnet)?;
    if r.app.data_path.is_some() {
        check(
            old.is_none_or(|s| s.stopped || s.current.app.data_path.is_none()),
            "Stop the previous writer before redeploying persistent storage",
        )?;
        let vol = format!("{}_data", name(id));
        run(&[
            "docker",
            "volume",
            "create",
            "--label",
            &format!("rosplus.app={id}"),
            &vol,
        ])?;
        check(
            run(&[
                "docker",
                "volume",
                "inspect",
                "--format",
                r#"{{index .Labels "rosplus.app"}}"#,
                &vol,
            ])? == id,
            "Conflicting volume",
        )?;
    }
    if !rollback && r.app.static_site {
        r.app.snapshot = Some(starters::publish(files.ok_or("Missing site")?)?);
    }
    let mut next = f.clone();
    next.insert(
        id.into(),
        Service {
            current: r.clone(),
            previous: old.map(|s| s.current.clone()),
            stopped: false,
        },
    );
    if let Err(e) = compose(id, &r, "up")
        .and_then(|_| healthy(&r))
        .and_then(|_| commit(f, &next))
    {
        let _ = compose(id, &r, "down");
        return Err(e);
    }
    if let Some(s) = old {
        compose(id, &s.current, "down")
            .map_err(|_| "Deployed, but previous container cleanup failed")?;
    }
    Ok(format!("Healthy • {id}\n{}", r.digest))
}
fn action(f: &Fleet, id: &str, op: &str) -> Result<String> {
    let s = f.get(id).ok_or("Unknown app")?;
    let r = &s.current;
    let mut next = f.clone();
    match op {
        "logs" | "stats" => return observe(id, r, op == "logs"),
        "info" => {
            return Ok(format!(
                "{}\n{}\n{} • {}\n{}",
                r.app.preview(id),
                r.digest,
                Revision::network(id),
                r.ip(0),
                if s.stopped { "Stopped" } else { "Enabled" }
            ))
        }
        "stop" | "remove" | "restart" | "start" => {}
        _ => return Err("Unsupported operation".into()),
    }
    next.get_mut(id).unwrap().stopped = true;
    if !s.stopped {
        commit(f, &next)?;
        compose(id, r, "stop")?;
    }
    if op == "remove" {
        compose(id, r, "down")?;
        next.remove(id);
        commit(f, &next)?;
    } else if op != "stop" {
        r.app.budget(available()?)?;
        compose(id, r, "start")?;
        let mut online = next.clone();
        online.get_mut(id).unwrap().stopped = false;
        if let Err(e) = healthy(r).and_then(|_| commit(&next, &online)) {
            compose(id, r, "stop")?;
            return Err(e);
        }
    }
    Ok(format!("{id} • {op} OK"))
}
fn execute(mut req: Request) -> Result<String> {
    let mut op = req.op.as_str();
    let id = &req.id;
    let f: Fleet = if Path::new("fleet.json").exists() {
        serde_json::from_slice(&fs::read("fleet.json")?)?
    } else {
        Fleet::new()
    };
    match op {
        "containers" | "images" | "networks" | "volumes" | "usage" | "space" | "cleanup" => {
            return inventory::inspect(op, &f)
        }
        "connector" => {
            return cloud::connector(Some(req.secret.as_deref().ok_or("Missing token")?))
        }
        "disconnect" => return cloud::connector(None),
        "setup" | "wake" => {
            check(
                fs::read_to_string("/proc/sys/kernel/osrelease")?
                    .trim()
                    .ends_with("-rsp060"),
                "Install the 0.6.0 Docker kernel first",
            )?;
            return engine(op);
        }
        "memory-trial" | "memory-confirm" | "memory-cancel" => {
            check(f.values().all(|s| s.stopped), "Stop applications first")?;
            return engine::run(&["bash", "/etc/rosplus/config/limits.sh", op]);
        }
        "sleep" => {
            check(f.values().all(|s| s.stopped), "Stop apps first")?;
            return engine(op);
        }
        "status" => {
            return Ok(if !Path::new("installed").exists() {
                "Run rsp app setup".into()
            } else if run(&["systemctl", "is-active", "docker"]).is_ok() {
                "Docker active".into()
            } else {
                "Docker stopped".into()
            })
        }
        "list" => {
            return Ok(f
                .iter()
                .map(|(k, v)| {
                    format!(
                        "{k}  {:?}  {}  {}",
                        v.current.app.access,
                        v.current.app.hostname,
                        if v.stopped {
                            "Stopped"
                        } else if delivery::watching(k) {
                            "Auto ↻"
                        } else {
                            "Enabled"
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "ca" => return Ok(fs::read_to_string("ca.crt")?),
        _ => target(id)?,
    }
    if matches!(op, "watch" | "unwatch" | "refresh") {
        let live = f.get(id).ok_or("Deploy first")?;
        if op == "unwatch" {
            return delivery::watch(id, false);
        }
        let app = &live.current.app;
        check(
            !app.static_site && app.data_path.is_none() && !app.image.contains('@'),
            "Use a stateless image tag",
        )?;
        if op == "watch" {
            return delivery::watch(id, true);
        }
        if !delivery::watching(id) || live.stopped || pull(&app.image)? == live.current.digest {
            return Ok("Unchanged".into());
        }
        req.manifest = Some(app.clone());
        op = "deploy";
    }
    if matches!(op, "rollback" | "remove") || (req.op == "deploy" && delivery::watching(id)) {
        delivery::watch(id, false)?;
    }
    if op == "cloud-dns" {
        let s = f.get(id).ok_or("Deploy first")?;
        check(!s.stopped, "Start the app first")?;
        return cloud::publish(
            &s.current.app,
            req.secret.as_deref().ok_or("Missing token")?,
        );
    }
    if op == "secret" {
        let v = req.secret.ok_or("Missing value")?;
        check(
            !v.is_empty() && v.len() <= 8192 && !v.contains('\0'),
            "Invalid secret",
        )?;
        fs::create_dir_all(format!("secrets/{}", scope(id)))?;
        fs::write("secret.new", v)?;
        fs::set_permissions("secret.new", fs::Permissions::from_mode(0o444))?;
        fs::rename("secret.new", format!("secrets/{id}"))?;
        return Ok("Secret saved. Redeploy consumers.".into());
    }
    check(Path::new("installed").exists(), "Run rsp app setup")?;
    if matches!(op, "deploy" | "start" | "restart" | "rollback") {
        let controllers = fs::read_to_string("/sys/fs/cgroup/cgroup.controllers")?;
        check(["cpu","memory","pids"].iter().all(|c|controllers.split_whitespace().any(|v|v==*c)),
            "Missing resource controllers. On 0.6.0 use rsp app memory-trial --reboot and then rsp app memory-confirm")?;
    }
    if op == "history" {
        return run(&[
            "sqlite3",
            "history.db",
            &format!("SELECT * FROM events WHERE app='{id}' ORDER BY rowid DESC LIMIT 50"),
        ]);
    }
    if matches!(op, "logs" | "stats" | "info") {
        return action(&f, id, op);
    }
    check(
        matches!(
            op,
            "deploy" | "rollback" | "start" | "stop" | "restart" | "remove"
        ),
        "Unknown action",
    )?;
    run(&[
        "sqlite3",
        "history.db",
        "CREATE TABLE IF NOT EXISTS events(at TEXT,app TEXT,op TEXT,result TEXT,digest TEXT)",
    ])?;
    let result = match op {
        "deploy" | "rollback" => deploy(&f, id, req.manifest, op == "rollback", req.files),
        _ => action(&f, id, op),
    };
    let outcome = if result.is_ok() { "ok" } else { "failed" };
    let digest = result
        .as_ref()
        .ok()
        .and_then(|x| x.lines().nth(1))
        .unwrap_or("")
        .replace('\'', "''");
    run(&["sqlite3","history.db",&format!("INSERT INTO events VALUES(datetime('now'),'{id}','{op}','{outcome}','{digest}'); DELETE FROM events WHERE rowid <= (SELECT max(rowid)-2000 FROM events)")])?;
    if result.is_ok() && matches!(op, "deploy" | "rollback" | "remove") {
        starters::cleanup()?;
    }
    result
}
pub fn refresh(id: &str) -> bool {
    match read_request(Some(id)) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("{e}");
            false
        }
    }
}
fn read_request(auto: Option<&str>) -> Result<String> {
    check(unsafe { libc::geteuid() } == 0, "Owner helper only")?;
    unsafe {
        libc::umask(0o077);
    }
    let req = if let Some(id) = auto {
        target(id)?;
        Request {
            op: "refresh".into(),
            id: id.into(),
            manifest: None,
            secret: None,
            files: None,
        }
    } else {
        let mut buf = vec![];
        io::stdin().take(9000001).read_to_end(&mut buf)?;
        check(buf.len() <= 9000000, "Request too large")?;
        serde_json::from_slice(&buf).map_err(|_| "Invalid request")?
    };
    fs::create_dir_all(ROOT)?;
    fs::set_permissions(ROOT, fs::Permissions::from_mode(0o700))?;
    std::env::set_current_dir(ROOT)?;
    let lock = fs::File::create("lock")?;
    lock.try_lock().map_err(|_| "Deployment in progress")?;
    execute(req)
}
pub fn helper() -> bool {
    match read_request(None) {
        Ok(text) => {
            println!("{text}");
            true
        }
        Err(e) => {
            eprintln!("{e}");
            false
        }
    }
}
