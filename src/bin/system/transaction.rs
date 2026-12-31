use super::*;

#[derive(Serialize, Deserialize)]
struct Backup {
    version: String,
    kernel: String,
    files: Vec<(String, Option<u32>)>,
}
const CONFIG: &str = "boot/firmware/config.txt";
const TRIAL: &str = "boot/firmware/tryboot.txt";
const RELEASE: &str = "etc/rosplus-release";
// APT prints the installed version before the opening parenthesis only for
// replacements. Architecture tags also contain brackets but appear inside it.
fn additions_only(preview: &str) -> bool {
    preview.lines().all(|line| {
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some("Remv" | "Purg") => false,
            Some("Inst") => words.nth(1).is_some_and(|v| v.starts_with('(')),
            _ => true,
        }
    }) && preview.lines().any(|line| {
        line.starts_with("0 upgraded, ") && line.contains(" newly installed, 0 to remove")
    })
}
#[test]
fn apt_architecture_is_not_an_installed_version() {
    let ok = "0 upgraded, 1 newly installed, 0 to remove and 1 not upgraded.";
    for arch in ["arm64", "all"] {
        assert!(additions_only(&format!(
            "{ok}\nInst abc (1.0 Debian [{arch}])"
        )));
    }
    for change in [
        "Inst abc [1.0] (2.0 Debian [arm64])",
        "Remv abc",
        "Purg abc",
        "Inst abc",
    ] {
        assert!(!additions_only(&format!("{ok}\n{change}")));
    }
    assert!(!additions_only(
        "1 upgraded, 0 newly installed, 0 to remove"
    ));
    assert!(!additions_only(""));
}
fn trial_config(old: &str, v: &str) -> String {
    let mut text = old
        .lines()
        .filter(|s| !s.trim().starts_with("kernel=") && !s.trim().starts_with("device_tree="))
        .collect::<Vec<_>>()
        .join("\n");
    text.push_str(&format!(
        "\n[all]\nkernel=rsp-{v}-Image\ndevice_tree=rsp-{v}-board.dtb\n"
    ));
    text
}
impl System {
    fn live(&self) -> bool {
        self.root == Path::new("/")
    }
    fn control(&self, args: &[&str]) -> Result<()> {
        if self.live() {
            cmd("/usr/bin/systemctl", args)
        } else {
            Ok(())
        }
    }
    fn target(&self, name: &str) -> Result<PathBuf> {
        let mut current = self.root.clone();
        for p in name.split('/') {
            require(!p.is_empty() && p != "." && p != "..", "Path")?;
            current.push(p);
            require(!current.is_symlink(), "Symlink destination refused")?;
        }
        Ok(current)
    }
    fn snapshot(&self, p: &Package) -> Result<()> {
        let next = self.path("snapshot");
        if next.exists() {
            fs::remove_dir_all(&next)?
        }
        fs::create_dir(&next)?;
        let mut files = vec![];
        for e in &p.files {
            files.push(p.destination(&e.name)?.0)
        }
        files.push(RELEASE.into());
        if !p.kernel.is_empty() {
            require(
                !self
                    .root
                    .join(format!("usr/lib/modules/{}", p.kernel))
                    .exists(),
                "Use a unique kernel release",
            )?;
            require(!self.root.join(TRIAL).exists(), "Existing tryboot.txt")?;
            if self.live() {
                cmd("/usr/bin/mountpoint", &["-q", "/boot/firmware"])?;
            }
            files.extend([CONFIG.into(), TRIAL.into()]);
        }
        let mut b = Backup {
            version: p.version.clone(),
            kernel: p.kernel.clone(),
            files: vec![],
        };
        for (i, name) in files.into_iter().enumerate() {
            let path = self.target(&name)?;
            let mode = if path.try_exists()? {
                let meta = path.metadata()?;
                require(meta.is_file(), "Expected regular file")?;
                if name.starts_with("boot/") && name != CONFIG {
                    return Err(err("Boot file exists"));
                }
                atomic(&next.join(i.to_string()), File::open(path)?, 0o600)?;
                Some(meta.permissions().mode() & 0o777)
            } else {
                None
            };
            b.files.push((name, mode));
        }
        atomic(
            &next.join("index"),
            serde_json::to_vec(&b)?.as_slice(),
            0o600,
        )?;
        let prev = self.path("previous");
        if prev.exists() {
            fs::remove_dir_all(&prev)?
        }
        fs::rename(next, prev)?;
        File::open(&self.state)?.sync_all()
    }
    fn backup(&self) -> Result<Backup> {
        Ok(serde_json::from_slice(&fs::read(
            self.path("previous/index"),
        )?)?)
    }
    fn install(&self, p: &Package, work: &Path) -> Result<()> {
        for (i, e) in p.files.iter().enumerate() {
            let (name, mode) = p.destination(&e.name)?;
            atomic(
                &self.target(&name)?,
                File::open(work.join(i.to_string()))?,
                mode,
            )?;
        }
        if !p.kernel.is_empty() {
            let config = trial_config(&fs::read_to_string(self.target(CONFIG)?)?, &p.version);
            atomic(&self.target(TRIAL)?, config.as_bytes(), 0o644)?;
        }
        atomic(
            &self.target(RELEASE)?,
            format!("ROSPlus {}\n", p.version).as_bytes(),
            0o644,
        )?;
        self.control(&["daemon-reload"])?;
        if self.live() {
            cmd(
                "/usr/bin/timeout",
                &["10", "/usr/local/bin/rsp", "--version"],
            )?;
        }
        self.log(&format!("pending {}", p.version))?;
        remove(&self.path("ready"))?;
        println!(
            "5 min · {}",
            if p.kernel.is_empty() {
                "rsp confirm"
            } else {
                "rsp update --boot → rsp confirm"
            }
        );
        Ok(())
    }
    pub fn apply(&self, p: &Package, work: &Path) -> Result<()> {
        if !p.packages.is_empty() {
            require(self.live(), "APT disabled in tests")?;
            cmd("/usr/bin/apt-get", &["update"])?;
            // Explicit additions only. Refuse transactions that upgrade/remove existing packages.
            let mut apt = Command::new("/usr/bin/apt-get");
            apt.env("LC_ALL", "C")
                .env("DEBIAN_FRONTEND", "noninteractive")
                .args([
                    "-y",
                    "--no-remove",
                    "--no-upgrade",
                    "--no-install-recommends",
                    "install",
                    "--",
                ])
                .args(&p.packages);
            let preview = Command::new("/usr/bin/apt-get")
                .env("LC_ALL", "C")
                .arg("-s")
                .args(apt.get_args())
                .output()?;
            require(
                preview.status.success()
                    && additions_only(&String::from_utf8_lossy(&preview.stdout)),
                "APT would change existing packages",
            )?;
            self.log(&format!("apt + {}", p.packages.join(" ")))?;
            require(apt.status()?.success(), "APT")?;
        }
        self.snapshot(p)?;
        self.control(&["restart", "rsp-rescue.timer"])?;
        atomic(&self.path("pending"), p.version.as_bytes(), 0o600)?;
        if let Err(e) = self.install(p, work) {
            self.restore()?;
            return Err(e);
        }
        Ok(())
    }
    pub fn finish(&self, verb: &str) -> Result<()> {
        let b = self.backup()?;
        require(self.current()? == b.version, "Incomplete release")?;
        if verb == "trial" {
            require(
                !b.kernel.is_empty() && self.target(TRIAL)?.is_file(),
                "No trial kernel",
            )?;
            return self.control(&["reboot", "--reboot-argument=0 tryboot"]);
        }
        if self.live() {
            self.control(&["is-active", "--quiet", "ssh.service"])?;
            cmd(
                "/usr/bin/timeout",
                &["10", "/usr/local/bin/rsp", "--version"],
            )?;
        }
        if !b.kernel.is_empty() {
            require(
                fs::read_to_string(self.root.join("proc/sys/kernel/osrelease"))?.trim() == b.kernel,
                "Boot trial kernel first",
            )?;
            atomic(
                &self.target(CONFIG)?,
                File::open(self.target(TRIAL)?)?,
                0o644,
            )?;
        }
        self.log(&format!("confirmed {}", b.version))?;
        remove(&self.path("pending"))?;
        if !b.kernel.is_empty() {
            remove(&self.target(TRIAL)?)?
        }
        println!("ROSPlus {} OK", b.version);
        Ok(())
    }
    pub fn restore(&self) -> Result<()> {
        let b = self.backup()?;
        let running = !b.kernel.is_empty()
            && fs::read_to_string(self.root.join("proc/sys/kernel/osrelease"))?.trim() == b.kernel;
        // Preserve modules needed by a still-running kernel until reboot.
        for (i, (name, mode)) in b.files.iter().enumerate().rev() {
            if running && name.starts_with("usr/lib/modules/") {
                continue;
            }
            let dst = self.target(name)?;
            match mode {
                Some(m) => atomic(&dst, File::open(self.path(&format!("previous/{i}")))?, *m)?,
                None => remove(&dst)?,
            }
        }
        self.control(&["daemon-reload"])?;
        self.log(&format!("rollback {} -> {}", b.version, self.current()?))?;
        remove(&self.path("pending"))?;
        fs::rename(self.path("previous/index"), self.path("previous/restored"))?;
        println!("ROSPlus {}", self.current()?);
        if running {
            self.control(&["reboot"])?
        }
        Ok(())
    }
}
