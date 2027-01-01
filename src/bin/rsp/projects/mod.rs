//! Deployment boundary shared by the desktop and terminal.
mod cloud;
pub mod delivery;
mod engine;
mod inventory;
pub mod model;
mod proxy;
mod runtime;
pub mod starters;
use model::*;
pub use runtime::{helper, refresh};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const ROOT: &str = "/var/lib/rosplus-apps";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn check(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(message.to_string().into())
    }
}
pub fn draft(id: &str) -> Result<PathBuf> {
    target(id)?;
    Ok(
        PathBuf::from(std::env::var_os("HOME").ok_or("Missing HOME")?)
            .join(".config/rosplus/projects")
            .join(id)
            .with_extension("toml"),
    )
}
pub fn load(id: &str) -> Result<App> {
    let file = fs::File::open(draft(id)?)?;
    check(file.metadata()?.len() <= 65536, "Manifest too large")?;
    let mut text = String::new();
    file.take(65537).read_to_string(&mut text)?;
    App::parse(id, &text)
}
fn create(id: &str, image: &str, port: &str, site: bool) -> Result<String> {
    target(id)?;
    let mut app = App::parse(
        id,
        &format!(
            "image = {}\nport = {}\nhostname = \"{}.home.arpa\"\naccess = \"vpn\"\n",
            serde_json::to_string(image)?,
            port.parse::<u16>()?,
            id.split('/').rev().collect::<Vec<_>>().join(".")
        ),
    )?;
    app.static_site = site;
    save_new(id, &app)
}
fn save_new(id: &str, app: &App) -> Result<String> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = draft(id)?;
    fs::create_dir_all(file.parent().unwrap())?;
    let mut out = fs::OpenOptions::new()
        .mode(0o600)
        .create_new(true)
        .write(true)
        .open(&file)?;
    out.write_all(toml::to_string_pretty(&app)?.as_bytes())?;
    Ok(file.display().to_string())
}
pub fn policy(id: &str, access: Access, value: &str) -> Result<()> {
    let mut app = load(id)?;
    app.access = access;
    app.lan_ip = if access == Access::Lan {
        Some(value.trim().parse()?)
    } else {
        None
    };
    app.clients = if access == Access::Vpn && value.trim() != "*" {
        Some(value.split(',').map(|s| s.trim().to_owned()).collect())
    } else {
        None
    };
    app.validate(id)?;
    save_draft(id, &app)
}
fn save_draft(id: &str, app: &App) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let text = toml::to_string_pretty(app)?;
    check(text.len() <= 65536, "Manifest too large")?;
    let file = draft(id)?;
    let tmp = file.with_extension("tmp");
    let mut out = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    out.write_all(text.as_bytes())?;
    fs::rename(tmp, file)?;
    Ok(())
}
pub fn configure(id: &str, op: &str, input: &str) -> Result<()> {
    let mut app = load(id)?;
    match op {
        "budget" => {
            let v: Vec<_> = input.split_whitespace().collect();
            let [memory, cpu, count] = v.as_slice() else {
                return Err("Expected MiB CPU replicas".into());
            };
            app.memory_mib = memory.parse()?;
            app.cpu = cpu.parse()?;
            app.replicas = count.parse()?;
        }
        "domain" => app.hostname = input.trim().to_ascii_lowercase(),
        "storage" => app.data_path = (input != "off").then(|| input.to_owned()),
        "variable" => {
            let (key, value) = input.split_once('=').ok_or("Expected KEY=value")?;
            app.env.insert(key.into(), value.into());
        }
        "reference" => {
            let (key, value) = input.split_once('=').ok_or("Expected KEY=secret-name")?;
            app.secrets
                .insert(key.into(), format!("{}/{value}", scope(id)));
        }
        _ => return Err("Unknown setting".into()),
    }
    app.validate(id)?;
    save_draft(id, &app)
}
pub fn local() -> Vec<String> {
    fn names(p: &Path) -> Vec<String> {
        fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect()
    }
    let mut list = vec![];
    if let Ok(file) = draft("a/b/c") {
        let root = file.ancestors().nth(3).unwrap();
        for p in names(root).into_iter().filter(|p| slug(p)) {
            for e in names(&root.join(&p)).into_iter().filter(|e| slug(e)) {
                for f in names(&root.join(&p).join(&e)) {
                    if let Some(s) = f.strip_suffix(".toml").filter(|s| slug(s)) {
                        list.push(format!("{p}/{e}/{s}"))
                    }
                }
            }
        }
    }
    list.sort();
    list
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    op: String,
    id: String,
    manifest: Option<App>,
    files: Option<starters::Site>,
    secret: Option<String>,
}

pub fn call(op: &str, id: &str, extra: &str) -> Result<String> {
    if op == "init" {
        let mut p = extra.split_whitespace();
        let image = p.next().ok_or("Expected IMAGE PORT")?;
        let port = p.next().ok_or("Expected IMAGE PORT")?;
        check(p.next().is_none(), "Expected IMAGE PORT")?;
        return create(id, image, port, false);
    }
    let manifest = if matches!(op, "plan" | "deploy") {
        Some(load(id)?)
    } else {
        None
    };
    if let Some(app) = &manifest {
        if op == "plan" {
            return Ok(app.preview(id));
        }
    }
    let request = Request {
        op: op.into(),
        id: id.into(),
        files: if manifest.as_ref().is_some_and(|a| a.static_site) {
            Some(starters::collect(id)?)
        } else {
            None
        },
        manifest,
        secret: matches!(op, "secret" | "cloud-dns" | "connector").then(|| extra.into()),
    };
    let mut proc = crate::admin("manage")
        .args(["projects", "system"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut pipe = proc.stdin.take().unwrap();
    let sent = serde_json::to_writer(&mut pipe, &request);
    drop(pipe);
    let out = proc.wait_with_output()?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        return Err(crate::core::metrics::safe(&msg).into());
    }
    sent?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(crate::core::metrics::safe)
        .collect::<Vec<_>>()
        .join("\n"))
}

pub fn cli(args: &[&str]) -> Result<()> {
    let text=match args{
 [kind @ ("static"|"echo"),id]=>starters::starter(kind,id)?,
 ["console",id]=>{target(id)?;check(delivery::console(id).status()?.success(),"Console unavailable")?;return Ok(())}
 ["github",id,repo,port]=>delivery::github(id,repo,port)?,
 ["import",scope,path]=>delivery::import(scope,path)?,
 ["init",id,image,port]=>call("init",id,&format!("{image} {port}"))?,
 ["edit",id]=>{check(Command::new("/usr/bin/nano").arg(draft(id)?).status()?.success(),"Editor failed")?;return Ok(())}
 ["secret",key]=>{
 target(key)?;
 check(!io::IsTerminal::is_terminal(&io::stdin()),"Pipe the secret on stdin or use the masked desktop field")?;
 let mut data=String::new();io::stdin().take(8193).read_to_string(&mut data)?;
 call("secret",key,data.trim_end_matches(['\r','\n']))?
 }
 [op @ ("watch"|"unwatch"|"plan"|"deploy"|"rollback"|"stop"|"start"|"restart"|"logs"|"stats"|"history"|"info"),id]=>{target(id)?;call(op,id,"")?}
 ["memory-trial","--reboot"]=>call("memory-trial","","")?,
 [op @ ("list"|"status"|"setup"|"sleep"|"wake"|"ca"|"memory-confirm"|"memory-cancel")]=>call(op,"","")?,
 ["remove",id,"--confirm"]=>{target(id)?;call("remove",id,"")?}
 []|["help"|"--help"]=>String::from("rsp app setup | status | sleep | wake | ca | list\nrsp app memory-trial --reboot | memory-confirm | memory-cancel\nrsp app static|echo PROJECT[/ENV/APP]\nrsp app github PROJECT/ENV/APP OWNER/REPO PORT\nrsp app import PROJECT/ENV compose.json\nrsp app console|watch|unwatch PROJECT/ENV/APP\nrsp app init PROJECT/ENV/APP IMAGE PORT\nrsp app edit|plan|deploy|info|logs|stats|history|stop|start|restart|rollback PROJECT/ENV/APP\nrsp app remove PROJECT/ENV/APP --confirm\nrsp app secret PROJECT/ENV/KEY < FILE"),
 _=>return Err("rsp app --help".into()),
 };
    println!("{text}");
    Ok(())
}
#[cfg(test)]
mod tests;
