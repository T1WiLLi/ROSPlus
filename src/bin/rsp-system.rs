//! Stable local receiver. Only this program and the login stub are outside normal releases.
#[path = "system/package.rs"]
mod package;
#[cfg(test)]
#[path = "system/tests.rs"]
mod tests;
#[path = "system/transaction.rs"]
mod transaction;
use package::{unpack, Package};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Result, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
const LIMIT: u64 = 128 * 1024 * 1024;
fn err(msg: &str) -> io::Error {
    io::Error::other(msg)
}
fn require(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(err(msg))
    }
}
fn cmd(name: &str, args: &[&str]) -> Result<()> {
    require(Command::new(name).args(args).status()?.success(), name)
}
fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        v => v,
    }
}
fn atomic(dst: &Path, source: impl Read, mode: u32) -> Result<()> {
    let parent = dst.parent().ok_or(err("Path"))?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".rsp-tmp-{}",
        dst.file_name().unwrap().to_string_lossy()
    ));
    remove(&tmp)?;
    let mut f = File::create_new(&tmp)?;
    io::copy(&mut source.take(LIMIT + 1), &mut f)?;
    require(f.metadata()?.len() <= LIMIT, "File too large")?;
    if !dst.starts_with("/boot/firmware") {
        f.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    f.sync_all()?;
    fs::rename(tmp, dst)?;
    File::open(parent)?.sync_all()
}
struct System {
    root: PathBuf,
    state: PathBuf,
}
impl System {
    fn path(&self, s: &str) -> PathBuf {
        self.state.join(s)
    }
    fn current(&self) -> Result<String> {
        let text = fs::read_to_string(self.root.join("etc/rosplus-release"))?;
        Ok(text
            .trim()
            .strip_prefix("ROSPlus ")
            .ok_or(err("Missing version"))?
            .into())
    }
    fn log(&self, msg: &str) -> Result<()> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path("history"))?;
        writeln!(file, "{now}  {msg}")?;
        file.sync_all()
    }
    fn dispatch(&self, verb: &str) -> Result<()> {
        let lock = File::create(self.path("lock"))?;
        if verb == "rescue" {
            lock.lock()?
        } else {
            lock.try_lock().map_err(|_| err("Update in progress"))?;
        }
        let pending = self.path("pending").exists();
        match verb {
            "history" => {
                let data = fs::read_to_string(self.path("history")).unwrap_or_default();
                for l in data.lines().rev().take(50) {
                    println!("{l}")
                }
                return Ok(());
            }
            "rollback" => return self.restore(),
            "rescue" => return if pending { self.restore() } else { Ok(()) },
            "confirm" | "trial" => {
                require(pending, "No pending update")?;
                return self.finish(verb);
            }
            "stage" | "check" | "apply" => {}
            _ => return Err(err("Unknown operation")),
        }
        if verb == "check" {
            println!("ROSPlus {}", self.current()?);
            if pending {
                println!("Pending: rsp confirm / rsp rollback");
                return Ok(());
            }
            if !self.path("ready").exists() {
                println!("No staged release");
                return Ok(());
            }
        }
        require(!pending, "Confirm or roll back first")?;
        let work = self.path("work");
        if work.exists() {
            fs::remove_dir_all(&work)?
        }
        fs::create_dir(&work)?;
        let result = self.process(verb, &work);
        let _ = fs::remove_dir_all(work);
        result
    }
    fn process(&self, verb: &str, work: &Path) -> Result<()> {
        let upload = verb == "stage";
        let ready = self.path("ready");
        let file = if upload {
            let incoming = work.join("incoming");
            let mut f = File::create(&incoming)?;
            let n = io::copy(&mut io::stdin().lock().take(LIMIT + 1), &mut f)?;
            require(n <= LIMIT, "Max 128 MiB")?;
            f.sync_all()?;
            incoming
        } else {
            ready.clone()
        };
        let p = unpack(
            &file,
            work,
            &self.current()?,
            &self.root.join("etc/rosplus/signers"),
        )?;
        println!("ROSPlus {} · {} files", p.version, p.files.len());
        if !p.packages.is_empty() {
            println!("APT (+) {}", p.packages.join(" "))
        }
        if !p.kernel.is_empty() {
            println!("Kernel {}", p.kernel)
        }
        for e in p
            .files
            .iter()
            .filter(|e| !e.name.starts_with("modules/"))
            .take(60)
        {
            println!("{}  {}", e.name, e.size)
        }
        if upload {
            fs::rename(file, ready)?;
            self.log(&format!("stage {}", p.version))
        } else if verb == "apply" {
            self.apply(&p, work)
        } else {
            Ok(())
        }
    }
}
fn main() -> Result<()> {
    require(unsafe { libc::geteuid() } == 0, "Root required")?;
    let args: Vec<_> = std::env::args().collect();
    require(args.len() == 2, "One operation required")?;
    unsafe {
        libc::umask(0o077);
        if args[1] == "stage" {
            libc::alarm(180);
        }
    }
    std::env::set_current_dir("/")?;
    std::env::set_var("PATH", "/usr/sbin:/usr/bin:/sbin:/bin");
    let state = PathBuf::from("/var/lib/rosplus-updater");
    fs::create_dir_all(&state)?;
    fs::set_permissions(&state, fs::Permissions::from_mode(0o700))?;
    System {
        root: "/".into(),
        state,
    }
    .dispatch(&args[1])
}
